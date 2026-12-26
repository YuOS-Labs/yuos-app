//! Terminal is ATerm, together with the tools Yu's agent calls.

mod mcp;
mod product;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    if std::env::var("YUOS_MCP_SERVER").as_deref() == Ok("1") {
        return mcp::run();
    }
    aterm::run(aterm::Host { name: "yuos-term", id: "com.yuos.Term" })
}
