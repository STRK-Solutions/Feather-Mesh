//! Local verification helper: print generated code; never execute it.
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.len() != 3 {
        return Err("usage: scientific_example PROJECT REFERENCE VERSION".into());
    }
    let project = mesh_core::peer::Project::open(&args[0])?;
    let selection = mesh_core::services::scientific::ProductSelection {
        reference: args[1].clone(),
        version: args[2].clone(),
    };
    println!(
        "{}",
        mesh_core::services::scientific::example(&project, &selection)?
    );
    Ok(())
}
