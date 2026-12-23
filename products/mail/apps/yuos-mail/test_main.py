"""Headless standalone Yu Mail contracts; no Thunderbird, GUI or live models."""

import json
import os
from pathlib import Path
import tempfile
import unittest
import uuid
from unittest.mock import patch

from test_support import load_local_module


email = load_local_module(
    Path(__file__).with_name("main.py"), "yuos_test_email_main", clear_modules=("_shared", "transport"),
)
DEFAULT_ACCOUNT = email.DEFAULT_ACCOUNT_ID
ALICE = f"{email.DEFAULT_PROFILE}:alice_example_com"




if __name__ == "__main__":
    unittest.main()


def test_manifest_is_valid_json():
    import json, pathlib
    p = pathlib.Path(__file__).with_name("app.json")
    if p.is_file():
        assert "id" in json.loads(p.read_text(encoding="utf-8"))


def test_invite_response_requests_os_calendar_write_with_mailbox_and_organizer():
    ics = (
        "BEGIN:VCALENDAR\r\nVERSION:2.0\r\nBEGIN:VEVENT\r\n"
        "UID:invite-test\r\nDTSTART:20261213T180000Z\r\n"
        "DTEND:20261213T183000Z\r\nSUMMARY:Invite test\r\n"
        "ORGANIZER:mailto:organizer@example.com\r\n"
        "END:VEVENT\r\nEND:VCALENDAR\r\n"
    )
    with tempfile.TemporaryDirectory() as data_dir:
        with patch.dict(os.environ, {"YUOS_DATA_DIR": data_dir}):
            email.store_incoming_message(
                DEFAULT_ACCOUNT,
                sender="Organizer <organizer@example.com>",
                to="local@yuos.local",
                subject="Invitation",
                body="Please see attached",
                rfc_message_id="<invite-test@yuos.local>",
                attachments=[{
                    "name": "invite.ics",
                    "content_type": "text/calendar",
                    "content": ics,
                }],
            )
            message_id = email.encode_message_id(
                DEFAULT_ACCOUNT, "INBOX", "<invite-test@yuos.local>",
            )
            with patch.object(
                email.calendar,
                "apply_invitation",
                return_value={"status": "approval_required", "approval_id": "ap-test"},
            ) as apply:
                result = email.cmd_invite_respond([
                    f"--account={DEFAULT_ACCOUNT}",
                    f"--id={message_id}",
                    "--response=accept",
                ])

    assert result == {"status": "approval_required", "approval_id": "ap-test"}
    apply.assert_called_once_with(
        ics,
        source_mailbox="local@yuos.local",
        organizer="organizer@example.com",
        response="accept",
        approval_id=None,
    )


def test_reply_message_preserves_rfc822_thread_headers():
    _, message = email.transport.build_rfc822_message(
        sender="local@example.com",
        to="sender@example.com",
        subject="Re: Update",
        body="Thanks",
        in_reply_to="<original@example.com>",
        references="<root@example.com> <original@example.com>",
    )

    assert message["In-Reply-To"] == "<original@example.com>"
    assert message["References"] == "<root@example.com> <original@example.com>"
    parsed = email.transport.parse_mime_bytes(message.as_bytes())
    assert parsed["in_reply_to"] == "<original@example.com>"
    assert parsed["references"] == "<root@example.com> <original@example.com>"


def test_gmail_read_state_updates_unread_label_for_matching_message():
    with patch.object(
        email.transport,
        "_oauth_json",
        side_effect=[
            {"messages": [{"id": "gmail-message-id"}]},
            {},
        ],
    ) as request:
        email.transport.set_remote_read(
            {"backend": "gmail"},
            folder="INBOX",
            rfc_message_id="<message@example.com>",
            unread=False,
        )

    request.assert_any_call(
        "gmail",
        "POST",
        f"{email.transport._GMAIL_API}/messages/gmail-message-id/modify",
        {"addLabelIds": [], "removeLabelIds": ["UNREAD"]},
    )


def test_gmail_move_updates_labels_without_losing_message():
    with patch.object(
        email.transport,
        "_oauth_json",
        side_effect=[
            {
                "labels": [
                    {"id": "INBOX", "name": "INBOX"},
                    {"id": "TRASH", "name": "TRASH"},
                ]
            },
            {"messages": [{"id": "gmail-message-id"}]},
            {},
        ],
    ) as request:
        email.transport.move_remote_message(
            {"backend": "gmail"},
            source_folder="INBOX",
            target_folder="Trash",
            rfc_message_id="<message@example.com>",
        )

    request.assert_any_call(
        "gmail",
        "POST",
        f"{email.transport._GMAIL_API}/messages/gmail-message-id/modify",
        {"addLabelIds": ["TRASH"], "removeLabelIds": ["INBOX"]},
    )


def test_offline_folder_refresh_keeps_local_folders_available():
    with tempfile.TemporaryDirectory() as data_dir:
        with patch.dict(os.environ, {"YUOS_DATA_DIR": data_dir}):
            with email._mailbox_rw() as conn:
                conn.execute(
                    "UPDATE accounts SET backend = 'gmail' WHERE id = ?",
                    (DEFAULT_ACCOUNT,),
                )
            with patch.object(
                email.transport,
                "fetch_remote_folders",
                side_effect=RuntimeError("offline"),
            ):
                result = email.cmd_folders([f"--account={DEFAULT_ACCOUNT}"])

    assert any(folder["id"] == "INBOX" for folder in result["folders"])
    assert result["sync_error"] == "offline"


def test_fts_replacement_removes_old_terms_and_indexes_new_content():
    with tempfile.TemporaryDirectory() as data_dir:
        with patch.dict(os.environ, {"YUOS_DATA_DIR": data_dir}):
            email.store_incoming_message(
                DEFAULT_ACCOUNT,
                sender="sender@example.com",
                to="local@yuos.local",
                subject="Old searchable phrase",
                body="old body term",
                rfc_message_id="<replace@example.com>",
            )
            email.store_incoming_message(
                DEFAULT_ACCOUNT,
                sender="sender@example.com",
                to="local@yuos.local",
                subject="New searchable phrase",
                body="new body term",
                rfc_message_id="<replace@example.com>",
            )
            old = email.cmd_search(
                [f"--account={DEFAULT_ACCOUNT}", "--query=subject:Old"]
            )
            new = email.cmd_search(
                [f"--account={DEFAULT_ACCOUNT}", "--query=subject:New"]
            )

    assert old["messages"] == []
    assert len(new["messages"]) == 1
