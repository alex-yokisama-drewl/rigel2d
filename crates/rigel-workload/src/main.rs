//! `rigel-workload <directory>` — generate every declared workload into a
//! directory.
//!
//! The declarations are [`declarations`]. A new workload is another row there
//! and nothing else about this command changes.
//!
//! It reads nothing. The dimensions are committed source, and the only path it
//! touches is the one it was told to write into.

use std::path::PathBuf;
use std::process::ExitCode;

use rigel_workload::Dimensions;

/// Exit `2`: the command was not asked a question it could answer.
const MISUSE: u8 = 2;

/// Every workload this build knows how to generate.
///
/// Smallest first, so a run that is going to fail on a shared defect fails in
/// milliseconds rather than after three hundred megabytes. `long-animation` is
/// large in keyframes and small in bytes, so it sits second.
fn declarations() -> Vec<Dimensions> {
    vec![
        Dimensions::probe(),
        Dimensions::long_animation(),
        Dimensions::reference(),
        Dimensions::stress(),
    ]
}

fn main() -> ExitCode {
    let arguments: Vec<PathBuf> = std::env::args_os().skip(1).map(PathBuf::from).collect();
    let [directory] = arguments.as_slice() else {
        eprintln!("usage: rigel-workload <directory>");
        eprintln!("generates every declared workload into that directory.");
        return ExitCode::from(MISUSE);
    };

    for declared in declarations() {
        let name = declared.name.clone();
        match rigel_workload::build(&declared) {
            Ok(built) => match built.write_into(directory) {
                Ok(path) => {
                    let achieved = &built.achieved;
                    println!(
                        "{name}: {} bytes — {} parts, {} tree entries ({} physics), \
                         {} vertices, {} triangles, {} parameters, {} bindings, {} textures",
                        built.bytes.len(),
                        achieved.parts,
                        achieved.tree_entries,
                        achieved.physics_nodes,
                        achieved.vertices,
                        achieved.triangles,
                        achieved.parameters,
                        achieved.bindings,
                        achieved.textures,
                    );
                    println!(
                        "  deformers: {} cages and {} chain deformers, nesting {} deep",
                        achieved.cages, achieved.chain_deformers, achieved.deformer_nesting,
                    );
                    println!(
                        "  drawing: {} mask references ({} on a composite), \
                         {} non-normal blend modes, {} opacity bindings, \
                         selector group of {}",
                        achieved.mask_references,
                        achieved.masked_composites,
                        achieved.non_normal_blend_modes,
                        achieved.opacity_bindings,
                        achieved.selector_group,
                    );
                    // **An outcome, and the builder's own reading of it.** What
                    // a frame actually performs is asserted in
                    // crates/rigel-runtime/tests/acceptance/, which is the only
                    // place a frame exists.
                    println!(
                        "  {} composites install cannot flatten",
                        achieved.unflattened_composites,
                    );
                    for (at, animation) in achieved.animations.iter().enumerate() {
                        println!(
                            "  animation {at}: {} tracks, {} keyframes, \
                             median {} per track, longest {}",
                            animation.tracks,
                            animation.keyframes,
                            animation.keyframe_median,
                            animation.keyframe_peak,
                        );
                    }
                    println!("  {}", path.display());
                }
                Err(error) => {
                    eprintln!("{name}: could not be written: {error}");
                    return ExitCode::FAILURE;
                }
            },
            Err(problems) => {
                eprintln!("{name}: cannot be built as declared");
                for problem in problems {
                    eprintln!("  {problem}");
                }
                return ExitCode::FAILURE;
            }
        }
    }
    ExitCode::SUCCESS
}
