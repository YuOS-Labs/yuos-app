# Translation attribution

The Simplified Chinese interface catalogs and the English proofing data of WordCraft and PdfCraft come from
[storytold/craft-i18n](https://github.com/storytold/craft-i18n) (WordCraft's catalog at
`217f4130d7d3dbb21a160f23f6b0021918906cc0`, PdfCraft's at `866aff71dd63d8369eb100b9c432b5af1400c22a`) under its licence
(MIT OR Apache-2.0). This repository added the missing rows, corrected wording and removed rows no source uses. The
credits below are upstream's for the files kept here.

| Locale | Translators | Migrated from |
|---|---|---|
| `zh-hans` | WordCraft: no individual credit recorded upstream; PdfCraft: PdfCraft contributors, clean-room; later additions AI-assisted, not separately native-reviewed; PhotoCraft: no individual credit recorded upstream; VectorCraft: mostly agent-written (`bflatastic`), not recorded as native-reviewed; FilmCraft: no individual credit recorded upstream; CADCraft: @mayloglog; ArtCraft Launcher: no individual credit recorded upstream; PdfCraft (pdfcraft#162, redaction messages): @eliets2, AI assistance not stated, not reviewed by a native speaker; PdfCraft (pdfcraft#2298, "Coming soon"): @snipeTR, AI assistance not stated, not recorded as native-reviewed; PdfCraft (pdfcraft#5880, "Preferences → JavaScript"): @austin62jake with Claude Code, AI-assisted, not recorded as native-reviewed; PdfCraft (pdfcraft#5699, native script prompts): @FredApps, AI-assisted, not reviewed by a native speaker | `wordcraft@67a0e72`, `pdfcraft@ecdd1e6`, `photocraft@2772ac1`, `vectorcraft@73f40e3`, `filmcraft@48088e3`, `cadcraft@c4d9e6a`, `craft-launcher@ad7f24a`, `pdfcraft#162`, `pdfcraft#2298`, `pdfcraft#5880`, `pdfcraft#5699` |

## PdfCraft: rows from open pull requests (moved after the cutover)

After PdfCraft read its catalogs from here (storytold/pdfcraft#6055, `pdfcraft@9ce6d89`), the
`pdfcraft.tsv` rows that 251 open PdfCraft pull requests added or changed were moved here with
`tools/sync_app.py`, one commit per PR (`pdfcraft#<N>: …`), PR heads as of 2026-11-04. Each credit
is the PR's GitHub author with what that PR records (its description, catalog header notes and
ATTRIBUTION changes); "with Claude Code" means the PR says it was made with Claude Code. Where
two PRs set the same row, the later PR head wins.

| Locale | Contributors |
|---|---|
| `zh-hans` | @abdulrahmanelnegery, @adeenir, @Alby407, @arjun-dureja, @Avinash-01ops, @berkeleyinc, @bonjourjules, @Buiko32, @Byxis, @ckiikc, @croquete1, @dimtrii, @dotCooCoo, @DWAA1660, @E55IDDIK, @earlvanze, @edurbs, @eliets2, @elsheikhayman, @excited-raccoon, @Flowershangfromthebranches, @gh0sted5456-us, @guillehr2, @H0ruu1, @hasan-sdaif, @Hathor875, @helenkwok, @ibraheem15, @ihsanmokhlisse, @jonathanwxh-cell, @Kaan88, @kalmarr, @kekeandzeyu, @kremit, @Lcoding15, @lukashold, @MarAvFe, @marcoarnulfo, @Mawfyy, @mjshfrvstj-sys, @pauliusiv123-rgb, @PerchAnton, @piyushgoel2808, @pschopen, @RiccardoTancredi, @RivanJarjes, @robertobulltech, @rolim-gabriel, @SandeepSheoran1995, @sll1679339710-arch, @snipeTR, @SulejmaniRodrigo, @sultannote101, @Victor476, @vksp2k7, @VoiceLessQ, @wdunn001, @YouseifUS, @YusufMntm, AI assistance not stated, not recorded as native-reviewed; @aalbertiarchitecte, @AdrianTM, @Alishahed, @ANDRIYXAA, @b1tninja, @BBQ-MAN, @bmh129, @bottelliemanuele-maker, @bulgariamitko, @ch0kemeister, @charlieruk, @CouchRiv, @Emerald313, @fitb-greg, @garpu-ng, @Harrison-Booth, @huppiflupp, @jcl-bit, @krichelj, @Kronbii, @lev-n, @lleteliert, @Lombardi2003, @lukashold, @Manideepvelchuri, @marcintrojnacki, @max1e6, @mtlcl410, @nemoxion, @nicolasfalesy, @ohagmann, @pechnikov2026-star, @regendorf-ux, @simscorpbs, @Tan1pawat, @wskscorpz, @xingangzhao-oss with Claude Code, AI-assisted, not recorded as native-reviewed; @ArturFaleiros, @DarthFlip, @depaolaluigi123, @durtyrobbin, @edurbs, @eliassader, @enriquemelzer-bit, @gh0sted5456-us, @guillehr2, @i-Subrat-03, @kinower, @KyleKassen, @Lcoding15, @MatrixMagician, @mendax-iitm, @mjshfrvstj-sys, @outragedevs, @robertobulltech, @texjer, @xanaddams, @Yossizz, AI-assisted (tool not named), not recorded as native-reviewed; @durtyrobbin, @JiangWY666, @robertobulltech with OpenAI Codex, AI-assisted, not recorded as native-reviewed; @lukashold, @pedrocaluiz with Claude, AI-assisted, not recorded as native-reviewed |

## WordCraft: region names and the "Language (Region)" template

WordCraft builds a name such as "Spanish (Mexico)" from the translated language and the translated
region. The `{language} ({region})` template (only where a locale's brackets differ: `ja`, `ko`,
`zh-hans` and `zh-hant`) and the 69 region names (country or region, "U.A.E." to "South Africa") are
in `wordcraft.tsv` of every locale that has one. Contributor: Martin Ball with Claude Code (Claude
Sonnet 5.5), AI-assisted: written by the model from the plain meaning of the English, with no other
product's localisation consulted. **No native speaker has reviewed these rows.** Names are the
neutral, standard short forms; "Hong Kong SAR" and "Macao SAR" use each locale's word for special
administrative region.

## WordCraft: the Watermark dialog strings (storytold/wordcraft#5735)

Eight rows in `wordcraft.tsv` of every locale that has one (35): "No watermark", "Picture
watermark", "Text watermark", "Select Picture…", "Washout", "Semitransparent", "Transparency:" and
"Select a picture first.", next to each catalog's existing watermark rows. Where a catalog already
had "Washout" its wording is kept (11 locales). Contributor: Martin Ball with Claude Code (Claude
Sonnet 5.5), AI-assisted: written by the model from the plain meaning of the English, reusing each
catalog's own words for watermark, picture and transparency, with no other product's localisation
consulted. **No native speaker has reviewed these rows.**

## Language data

Every file under `language-data/` ([ADR 0004](docs/adr/0004-third-party-language-data.md),
[ADR 0005](docs/adr/0005-language-data-lives-here.md)), with its author, source, licence and
Licence class. Upstream files are kept unmodified. These rows moved here with the files from
WordCraft (`wordcraft@a88e00525`, `assets/hyphenation/` and `assets/spelling/`), byte for byte.
The checker (`crates/craft-i18n-tests/tests/language_data.rs`) fails when a file has no row or
more than one, a row has no file, the licence is empty or copyleft that can't be embedded (LGPL,
GPL, AGPL, CC-BY-SA), or the class isn't Embeddable. The licence table was signed off on
2026-11-01 ([ADR 0004](docs/adr/0004-third-party-language-data.md)). Language packs aren't
committed: `language-data/manifest.toml` records each pack file's source, licence and class
([format](docs/language-data-format.md)). `language-data/licences/<SPDX id>.txt` are the standard
licence texts from [spdx/license-list-data](https://github.com/spdx/license-list-data) @
`31846481de7ea17d92f2f46fad76abe58b2e9bb0`, copied verbatim as each licence permits.

| File | Author | Source | Licence | Licence class | Notes |
|---|---|---|---|---|---|
| `language-data/en-us/hyphenation.pat` | DesignCraft contributors (generated) | trained from the Moby list by DesignCraft's patgen | Public Domain (CC0-1.0) | Embeddable | Our own Liang hyphenation patterns (no TeX patterns) |
| `language-data/en-us/en-us.dic` | Grady Ward (Moby Hyphenator II word list); converted by DesignCraft contributors | https://www.gutenberg.org/ebooks/3204 (file `mhyph.txt`, SHA-256 `eeb30474c86b8af3469035ec1a0913e35905325ca885290db9dfed9881e230ac`), via DesignCraft | Public Domain | Embeddable | ~165k words with break points; drives spelling and hyphenation. Modified: removed common typos teh, abd, nad, ur, u, r (`crates/craft-i18n-tests/examples/strip_typos.rs`; matches craft-proof 9e5862a's generator exclusions) |
| `language-data/en-us/en-extra.txt` | WordCraft contributors | original word list written for WordCraft (common modern words the Moby list lacks); no other dictionary copied | MIT OR Apache-2.0 | Embeddable | ~240 lowercase English base forms supplementing spelling (#520), including British spellings (#40) |
| `language-data/en-us/en-variants.txt` | WordCraft contributors | original list written for WordCraft from general knowledge of English spelling; no other dictionary or variant list copied | MIT OR Apache-2.0 | Embeddable | ~280 American/British spelling pairs (-or/-our, -er/-re, -ize/-ise, -yze/-yse, -ense/-ence, doubled l, ae/oe…) with a policy per English: en-US, en-CA and the British-spelling Englishes (#1281, #1045) |
| `language-data/ru/ru-extra.txt` | WordCraft contributors | original word list written for WordCraft (common modern Russian words older Hunspell dictionaries lack, with their declension classes); no other dictionary copied | MIT OR Apache-2.0 | Embeddable | ~200 Russian base forms supplementing spelling; their forms are generated by craft-proof (`crates/proof/src/ru/extra.rs` in craft-libs) |
| `language-data/en-us/spelling.aff` | Kevin Atkinson (SCOWL); affix file from Geoff Kuenning's Ispell | https://github.com/en-wl/wordlist/releases/tag/rel-2026.02.25 (`hunspell-en_US-2026.02.25.zip`, SHA-256 `ac8e73310e951d88c52c2cf2ba54ceaca34f8486a81630ac8a75dc5f931179f9`; file `en_US.aff`, SHA-256 `526e1dc32d1c0e8806dd72809c017b5546f2104b08b9424a4c47311aca526cca`), bundled unmodified, renamed | BSD-3-Clause (Ispell's BSD licence, clause 4 removed with Geoff Kuenning's permission) | Embeddable | Hunspell affix rules for the American SCOWL dictionary |
| `language-data/en-us/spelling.dic` | Kevin Atkinson (SCOWL); affix file from Geoff Kuenning's Ispell | https://github.com/en-wl/wordlist/releases/tag/rel-2026.02.25 (`hunspell-en_US-2026.02.25.zip`, SHA-256 `ac8e73310e951d88c52c2cf2ba54ceaca34f8486a81630ac8a75dc5f931179f9`; file `en_US.dic`, SHA-256 `ab012ae86ce4b46b60db5b150869288de9c4a87bc747911764e582125b1b961e`), bundled unmodified, renamed | LicenseRef-SCOWL (permissive: use, copy, modify, distribute and sell, keeping the notice) AND Benjamin Titze's permissive notice | Embeddable | SCOWL size 60 American English word list (~47.5k stems), Hunspell format |
| `language-data/en-us/LICENCE-SCOWL.txt` | Kevin Atkinson (SCOWL); affix file from Geoff Kuenning's Ispell | https://github.com/en-wl/wordlist/releases/tag/rel-2026.02.25 (`hunspell-en_US-2026.02.25.zip`, SHA-256 `ac8e73310e951d88c52c2cf2ba54ceaca34f8486a81630ac8a75dc5f931179f9`; file `README_en_US.txt`, SHA-256 `d63c711523fc9504fb71e1278489c6d7bb8cafcba75158c107cd17844955470f`), bundled unmodified, renamed | LicenseRef-SCOWL (permissive: use, copy, modify, distribute and sell, keeping the notice) AND Benjamin Titze's permissive notice AND BSD-3-Clause (Ispell's BSD licence, clause 4 removed with Geoff Kuenning's permission) | Embeddable | The upstream README with the full copyright and licence notices (SCOWL, Ispell BSD, Benjamin Titze); shown in About |
| `language-data/en-gb/spelling.aff` | Kevin Atkinson (SCOWL); affix file from Geoff Kuenning's Ispell | https://github.com/en-wl/wordlist/releases/tag/rel-2026.02.25 (`hunspell-en_GB-ise-2026.02.25.zip`, SHA-256 `d6fbb91ae7824c52fb02f74d7bc2cd9092f130faec60f42326a59437fa7247a3`; file `en_GB-ise.aff`, SHA-256 `e5478627cc7413a2874134b518c9a3dc667a8886414c72ed47eea65185bd3a88`), bundled unmodified, renamed | BSD-3-Clause (Ispell's BSD licence, clause 4 removed with Geoff Kuenning's permission) | Embeddable | Hunspell affix rules for the British, -ise SCOWL dictionary |
| `language-data/en-gb/spelling.dic` | Kevin Atkinson (SCOWL); affix file from Geoff Kuenning's Ispell | https://github.com/en-wl/wordlist/releases/tag/rel-2026.02.25 (`hunspell-en_GB-ise-2026.02.25.zip`, SHA-256 `d6fbb91ae7824c52fb02f74d7bc2cd9092f130faec60f42326a59437fa7247a3`; file `en_GB-ise.dic`, SHA-256 `4fdb00d235ac2f0634f455f757ba15036261f1557e1b693ac264ee42dbd7c7eb`), bundled unmodified, renamed | LicenseRef-SCOWL (permissive: use, copy, modify, distribute and sell, keeping the notice) AND Benjamin Titze's permissive notice | Embeddable | SCOWL size 60 British, -ise English word list (~47.5k stems), Hunspell format |
| `language-data/en-gb/LICENCE-SCOWL.txt` | Kevin Atkinson (SCOWL); affix file from Geoff Kuenning's Ispell | https://github.com/en-wl/wordlist/releases/tag/rel-2026.02.25 (`hunspell-en_GB-ise-2026.02.25.zip`, SHA-256 `d6fbb91ae7824c52fb02f74d7bc2cd9092f130faec60f42326a59437fa7247a3`; file `README_en_GB-ise.txt`, SHA-256 `72827bd23b623a253f7928657d68a7b020eea3c7ab8bdfbb1e61323bc8b010c4`), bundled unmodified, renamed | LicenseRef-SCOWL (permissive: use, copy, modify, distribute and sell, keeping the notice) AND Benjamin Titze's permissive notice AND BSD-3-Clause (Ispell's BSD licence, clause 4 removed with Geoff Kuenning's permission) | Embeddable | The upstream README with the full copyright and licence notices (SCOWL, Ispell BSD, Benjamin Titze); shown in About |
| `language-data/en-ca/spelling.aff` | Kevin Atkinson (SCOWL); affix file from Geoff Kuenning's Ispell | https://github.com/en-wl/wordlist/releases/tag/rel-2026.02.25 (`hunspell-en_CA-2026.02.25.zip`, SHA-256 `29fe0050408c35614f22bea84338b4256962c89f5ef25dac5038325bcb86f424`; file `en_CA.aff`, SHA-256 `aea72d514c3cddf174c4a5370472ea71ad996ff85e275e98bc70b6e173e2f8ec`), bundled unmodified, renamed | BSD-3-Clause (Ispell's BSD licence, clause 4 removed with Geoff Kuenning's permission) | Embeddable | Hunspell affix rules for the Canadian SCOWL dictionary |
| `language-data/en-ca/spelling.dic` | Kevin Atkinson (SCOWL); affix file from Geoff Kuenning's Ispell | https://github.com/en-wl/wordlist/releases/tag/rel-2026.02.25 (`hunspell-en_CA-2026.02.25.zip`, SHA-256 `29fe0050408c35614f22bea84338b4256962c89f5ef25dac5038325bcb86f424`; file `en_CA.dic`, SHA-256 `0f0c1251da839f68a894fc26e5cb20e689932e19c27ae7067f35d21362c910a6`), bundled unmodified, renamed | LicenseRef-SCOWL (permissive: use, copy, modify, distribute and sell, keeping the notice) AND Benjamin Titze's permissive notice | Embeddable | SCOWL size 60 Canadian English word list (~47.5k stems), Hunspell format |
| `language-data/en-ca/LICENCE-SCOWL.txt` | Kevin Atkinson (SCOWL); affix file from Geoff Kuenning's Ispell | https://github.com/en-wl/wordlist/releases/tag/rel-2026.02.25 (`hunspell-en_CA-2026.02.25.zip`, SHA-256 `29fe0050408c35614f22bea84338b4256962c89f5ef25dac5038325bcb86f424`; file `README_en_CA.txt`, SHA-256 `e9c5ac6a3bbd051172c85b558e0471b96f9a13f941cfe468d41893bdeb745933`), bundled unmodified, renamed | LicenseRef-SCOWL (permissive: use, copy, modify, distribute and sell, keeping the notice) AND Benjamin Titze's permissive notice AND BSD-3-Clause (Ispell's BSD licence, clause 4 removed with Geoff Kuenning's permission) | Embeddable | The upstream README with the full copyright and licence notices (SCOWL, Ispell BSD, Benjamin Titze); shown in About |
| `language-data/en-au/spelling.aff` | Kevin Atkinson (SCOWL, with Australian data by Benjamin Titze); affix file from Geoff Kuenning's Ispell | https://github.com/en-wl/wordlist/releases/tag/rel-2026.02.25 (`hunspell-en_AU-2026.02.25.zip`, SHA-256 `f85471593b9744f64298c02d07fb62d58926bf81fb5e4552e2bac645bfa401e0`; file `en_AU.aff`, SHA-256 `ac336f168b018b45aa15ce510184632980dbc80841b599713f46be456e70dc6f`), bundled unmodified, renamed | BSD-3-Clause (Ispell's BSD licence, clause 4 removed with Geoff Kuenning's permission) | Embeddable | Hunspell affix rules for the Australian SCOWL dictionary |
| `language-data/en-au/spelling.dic` | Kevin Atkinson (SCOWL, with Australian data by Benjamin Titze); affix file from Geoff Kuenning's Ispell | https://github.com/en-wl/wordlist/releases/tag/rel-2026.02.25 (`hunspell-en_AU-2026.02.25.zip`, SHA-256 `f85471593b9744f64298c02d07fb62d58926bf81fb5e4552e2bac645bfa401e0`; file `en_AU.dic`, SHA-256 `2252ef7866813727361b62017fede34da7888e7ab278163055cb931bcb368189`), bundled unmodified, renamed | LicenseRef-SCOWL (permissive: use, copy, modify, distribute and sell, keeping the notice) AND Benjamin Titze's permissive notice | Embeddable | SCOWL size 60 Australian English word list (~47.5k stems), Hunspell format |
| `language-data/en-au/LICENCE-SCOWL.txt` | Kevin Atkinson (SCOWL, with Australian data by Benjamin Titze); affix file from Geoff Kuenning's Ispell | https://github.com/en-wl/wordlist/releases/tag/rel-2026.02.25 (`hunspell-en_AU-2026.02.25.zip`, SHA-256 `f85471593b9744f64298c02d07fb62d58926bf81fb5e4552e2bac645bfa401e0`; file `README_en_AU.txt`, SHA-256 `1c1dfb5a2331ec9492b9692917760aff5aaadbb6a4c71dc1fd6eb70a82f185ca`), bundled unmodified, renamed | LicenseRef-SCOWL (permissive: use, copy, modify, distribute and sell, keeping the notice) AND Benjamin Titze's permissive notice AND BSD-3-Clause (Ispell's BSD licence, clause 4 removed with Geoff Kuenning's permission) | Embeddable | The upstream README with the full copyright and licence notices (SCOWL, Ispell BSD, Benjamin Titze); shown in About |

## WordCraft descriptive feature names (2026-11-08)

The Diagram and Decorative Text labels and related messages were added in `ar`, `bg`,
`cs`, `da`, `de`, `es`, `et`, `fr`, `hr`, `hu`, `it`, `ja`, `ko`, `nl`, `pl`, `pt-br`,
`ro`, `ru`, `sl`, `sr`, `sr-latn`, `sv`, `tr`, `uk`, `vi`, `zh-hans` and `zh-hant`.
Written by @FredApps, AI-assisted with a coding agent (the tool was not recorded when
the rows were drafted), from the plain meaning of the English; no native-speaker review
has been recorded. No other product's localisation was consulted. Existing translations
and their credits remain unchanged. The new rows are additive so earlier app pins retain
their labels. After review in craft-i18n#211, Diagram in `ar`, `bg`, `de`, `et` and `uk`
was changed to a schema/scheme word so it no longer repeats the Chart label. In `sv` it
equals Chart ("Diagram") by choice, confirmed by @FredApps, a native speaker, in
craft-i18n#211. In `da` and `hu` it still equals Chart, pending a native speaker's choice.
