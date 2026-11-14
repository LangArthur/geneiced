//! Writes a generated fictional tree into a library, for manual and
//! performance testing:
//!
//! ```text
//! cargo run -p geneiced-storage --example generate_tree -- <library> [generations] [parent %] [repeated]
//! ```
//!
//! Then start the application on that library with the `GENEICED_LIBRARY`
//! environment variable. `repeated` persons get a second line to an existing
//! ancestor, so that the tree has repeated nodes (pedigree collapse).

#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::path::PathBuf;
use std::process::ExitCode;

use futures_executor::block_on;
use geneiced_core::generator::{GeneratorConfig, generate};
use geneiced_core::{FamilyTree, Operation, ParentSlot, PersonId};
use geneiced_storage::Library;

fn argument<T: std::str::FromStr>(args: &[String], index: usize, default: T) -> Result<T, String> {
    match args.get(index) {
        Some(value) => value
            .parse()
            .map_err(|_| format!("invalid argument {value:?}")),
        None => Ok(default),
    }
}

/// Links `count` persons missing their first parent to the father of
/// another person of the same generation.
fn collapse(tree: &FamilyTree, count: usize) -> Vec<Operation> {
    let mut by_generation: Vec<Vec<PersonId>> = vec![vec![tree.root()]];
    loop {
        let next: Vec<PersonId> = by_generation[by_generation.len() - 1]
            .iter()
            .flat_map(|person| {
                let parents = tree.parents(*person);
                [parents.first, parents.second]
            })
            .flatten()
            .collect();
        if next.is_empty() {
            break;
        }
        by_generation.push(next);
    }
    let mut operations = Vec::new();
    for generation in by_generation.iter().skip(3) {
        if operations.len() >= count {
            break;
        }
        let orphan = generation
            .iter()
            .find(|person| tree.parents(**person).first.is_none());
        let father = generation
            .iter()
            .find_map(|person| tree.parents(*person).first);
        if let (Some(orphan), Some(father)) = (orphan, father) {
            operations.push(Operation::SetParent {
                child: *orphan,
                slot: ParentSlot::First,
                old: None,
                new: Some(father),
            });
        }
    }
    operations
}

fn run(args: &[String]) -> Result<(), String> {
    let library_path: PathBuf = args
        .first()
        .ok_or("usage: generate_tree <library> [generations] [parent %] [repeated]")?
        .into();
    let generations = argument(args, 1, 10)?;
    let parent_probability = argument(args, 2, 85)?;
    let repeated = argument(args, 3, 5)?;
    let mut generated = generate(GeneratorConfig {
        generations,
        parent_probability,
        seed: 0x5EED,
    })
    .map_err(|error| error.to_string())?;
    let links = collapse(&generated, repeated);
    generated
        .apply_all(&links)
        .map_err(|error| error.to_string())?;

    let library = Library::open(&library_path).map_err(|error| error.to_string())?;
    let root = generated
        .person(generated.root())
        .cloned()
        .ok_or("the generated tree has no root person")?;
    let opened = library
        .create_tree(generated.name(), root)
        .map_err(|error| error.to_string())?;

    // Everything but the root person, which the new tree already holds.
    let parts = generated.to_parts();
    let mut operations: Vec<Operation> = parts
        .places
        .into_iter()
        .map(Operation::InsertPlace)
        .collect();
    operations.extend(
        parts
            .persons
            .into_iter()
            .filter(|person| person.id != generated.root())
            .map(Operation::InsertPerson),
    );
    operations.extend(parts.parent_links.into_iter().map(|(child, slot, parent)| {
        Operation::SetParent {
            child,
            slot,
            old: None,
            new: Some(parent),
        }
    }));
    operations.extend(parts.events.into_iter().map(Operation::InsertEvent));
    block_on(opened.autosaver.persist(operations)).map_err(|error| error.to_string())?;
    block_on(opened.autosaver.flush()).map_err(|error| error.to_string())?;
    println!(
        "Created tree {} with {} persons ({} repeated lines) in {}",
        opened.id,
        generated.person_count(),
        links.len(),
        library_path.display()
    );
    Ok(())
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
