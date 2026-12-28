# Native Terminal provenance

The terminal, its windows and the agent behind `@` are
[ATerm](https://github.com/xiaoyu-work/ATerm), MIT, built from the commit pinned
in `yuos-term/Cargo.toml`. ATerm carries JetBrains Mono and Geist (SIL Open Font
License), Lucide outlines (ISC) and community colour schemes. It draws with
[iced](https://github.com/iced-rs/iced) (MIT) and keeps its grid in
[alacritty_terminal](https://github.com/alacritty/alacritty) (Apache-2.0), both
from crates.io.

`yuos-term/` adds what only Yu OS needs: the product's name and id, and the
native MCP server. That server runs the existing command backend
`apps/yuos-term/exec_backend.py` through a private library adapter. No OS
provider, capability authority or user state is copied into this product.
