//! Compile the case definitions used by cargo testmod into a borrowed table.
//! Cargo tracks `test_mod_cases` as a build dependency. No generated dist files are required.
#[cfg(not(feature = "test_mod_gen"))]
fn main() {
    println!("cargo:rerun-if-changed=build.rs");
}

#[cfg(feature = "test_mod_gen")]
use std::{
    env,
    error::Error,
    fs,
    io::{BufWriter, Write},
    path::PathBuf,
};

#[cfg(feature = "test_mod_gen")]
fn main() -> Result<(), Box<dyn Error>> {
    println!("cargo:rerun-if-changed=build.rs");
    let dir = PathBuf::from(env::var_os("OUT_DIR").ok_or("OUT_DIR")?);
    let mut out = BufWriter::new(fs::File::create(dir.join("cases.rs"))?);
    let table = test_mod_cases::verification_table();
    let mut lines = table.lines();
    let header = lines.next().ok_or("missing case header")?;
    writeln!(out, "const HEADER: &str = {header:?};")?;
    writeln!(out, "pub static BUNDLED: &[Case<'static>] = &[")?;
    for row in lines {
        let fields: Vec<_> = row.split('\t').collect();
        let motion: bool = fields.get(10).ok_or("motion")?.parse()?;
        let done_trigger: bool = fields.get(18).ok_or("done_trigger")?.parse()?;
        writeln!(out, "Case::new(&{fields:?}, {motion}, {done_trigger}),")?;
    }
    writeln!(out, "];")?;
    out.flush()?;
    Ok(())
}
