use yuos_tools::Result;

/// Yu reads the journal with tools of its own; this App has none.
fn main() {
    yuos_tools::main("yuos-logs", &[], |name, _| -> Result<_> { Err(format!("There is no {name}.")) });
}
