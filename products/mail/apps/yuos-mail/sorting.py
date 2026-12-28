"""What kind of mail a message is, and the sign-in code it brings. Nothing here leaves the computer."""

from __future__ import annotations

import re

# People write personal mail, machines write notices, and newsletters go to a list.
CATEGORIES = ("personal", "notice", "newsletter")

_CODE_WORD = re.compile(
    r"验证码|驗證碼|校验码|校驗碼|动态码|動態碼|动态密码|動態密碼|确认码|確認碼|登录码|登入碼|安全码"
    r"|\b(?:verification|security|confirmation|authentication|authorization|activation|access|log-?in|sign-?in|one[- ]time|single[- ]use)"
    r"\s+(?:pass)?(?:code|password|pin)\b|\bpasscode\b|\botp\b|\byour code(?: is|:)",
    re.IGNORECASE,
)
_CODE = re.compile(
    r"(?<![\w.,/#¥$€£-])(?:\d{3}[ -]\d{3}|\d{4,8}|[A-Z0-9]{3,4}-[A-Z0-9]{3,4}|(?=[A-Z]*\d)[A-Z0-9]{5,8})(?![\w%]|[.,/-]\d)"
)
# Numbers that belong to something else: a hotline, an order, a card.
_OTHER_NUMBER = re.compile(
    r"(?:拨打|致电|热线|电话|客服|尾号|编号|订单号?|单号|邮编|call|phone|tel|order|invoice|ending|no|copyright|©)[\s.:：#号]*(?:in\s+)?$",
    re.IGNORECASE,
)

# Senders that only ever announce something.
_ANNOUNCER = re.compile(
    r"(?:^|[-_.+])(?:notif(?:y|ier|ication|ications)|alerts?|security|billing|receipts?|invoices?|orders?|verif(?:y|ication)"
    r"|statements?|mailer-daemon|postmaster|bounces?|service|system|booking|shipping|account)(?:$|[-_.+\d])"
)
_ROBOT = re.compile(r"(?:^|[-_.+])(?:no-?_?reply|do-?_?not-?_?reply|auto(?:mated)?|robot|bot)(?:$|[-_.+\d])")


def code(subject: str, text: str) -> str:
    """The code for signing in or confirming that a message brings, or nothing."""
    for part in (subject, text[:4000]):
        for word in _CODE_WORD.finditer(part):
            after = part[word.end():word.end() + 160]
            before = part[max(0, word.start() - 60):word.start()]
            for found in [*_CODE.finditer(after), *reversed(list(_CODE.finditer(before)))]:
                near = found.string[max(0, found.start() - 14):found.start()]
                year = re.fullmatch(r"(?:19|20)\d\d", found[0]) and not re.search(r"(?:is|为|是|[:：])\s*$", near)
                if not year and not _OTHER_NUMBER.search(near):
                    return re.sub(r"[ -]", "", found[0]) if found[0].replace(" ", "").replace("-", "").isdigit() else found[0]
    return ""


def category(sender: str, *, known: bool, answers: bool, invitation: bool, unsubscribe: bool, has_code: bool) -> str:
    """Sort a message by its sender's address and headers. ``known`` people are those the owner wrote to."""
    name = sender.partition("@")[0].lower()
    announces, robot = bool(_ANNOUNCER.search(name)), bool(_ROBOT.search(name))
    if known or invitation or (answers and not announces and not robot):
        return "personal"
    if has_code or announces:
        return "notice"
    if unsubscribe:
        return "newsletter"
    return "notice" if robot else "personal"
