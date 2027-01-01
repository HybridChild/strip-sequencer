//! Compiles every `rust` block of `README.md` and `docs/FEATURES.md`, runs the program of the one
//! and the recipes of the other, and checks what the text says about them.
//!
//! Nothing here is a copy of a document. The code goes into a crate of its own together with
//! `docs/harness.rs`, which holds the tests and supplies what the documents leave to the reader,
//! such as the function that reads the clock.

use std::collections::HashMap;
use std::{env, fs, path::Path, process::Command};

/// What a line begins with that belongs at module scope, where every block can use it.
const ITEMS: [&str; 7] = [
    "use ", "static ", "const ", "fn ", "struct ", "impl ", "type ",
];

/// The variables that blocks use without saying where they come from.
const VARIABLES: &str = "
let now = millis();
let mut leds = Driver::<RGB8>(PhantomData);
let mut leds_rgbw = Driver::<RGBW<u8>>(PhantomData);
let pixels_rgbw = [[0u8; 4]; PIXELS];
let events = Events;
";

/// A `rust` block of a document.
struct Block<'a> {
    /// The heading that it is under.
    heading: &'a str,
    /// The number of its first line.
    line: usize,
    /// What goes to module scope.
    items: String,
    /// What goes into a function.
    statements: String,
}

fn rust_blocks(markdown: &str) -> Vec<Block<'_>> {
    let mut blocks = Vec::new();
    let mut heading = "";
    let mut lines = markdown.lines().enumerate();
    while let Some((number, line)) = lines.next() {
        if line.starts_with("```") {
            let body = lines
                .by_ref()
                .map(|(_, line)| line)
                .take_while(|line| *line != "```");
            let (items, statements) = split(body);
            if line == "```rust" {
                blocks.push(Block {
                    heading,
                    line: number + 2,
                    items,
                    statements,
                });
            }
        } else if line.starts_with('#') {
            heading = line.trim_start_matches('#').trim();
        }
    }
    let fences = markdown.matches("```rust").count();
    assert_eq!(
        blocks.len(),
        fences,
        "a block is indented, or not plain `rust`"
    );
    blocks
}

/// Splits the lines of a block into its items and its statements.
///
/// Either of them ends before the next line that is not indented, apart from a closing brace.
fn split<'a>(lines: impl Iterator<Item = &'a str>) -> (String, String) {
    let (mut items, mut statements) = (String::new(), String::new());
    let mut in_item = false;
    for line in lines {
        // A doc comment without its item would not compile.
        if line.starts_with("//") {
            continue;
        }
        if !line.is_empty() && !line.starts_with([' ', '}']) {
            in_item = ITEMS.iter().any(|keyword| line.starts_with(keyword));
        }
        let part = if in_item { &mut items } else { &mut statements };
        *part += line;
        *part += "\n";
    }
    (items, statements)
}

/// The source of the crate: the harness with the program of the README and the statements that it
/// names put in their places, then the items of the guide, and then a function for each block.
fn source(harness: &str, readme: &[Block], blocks: &[Block]) -> String {
    let [program] = readme else {
        panic!("the README has {} programs", readme.len());
    };
    assert_eq!(
        program.statements, "",
        "the README has code outside `main()`"
    );
    assert!(harness.contains("readme!();"));
    let program = format!("// README.md:{}\n{}", program.line, program.items);

    let setup = &blocks
        .iter()
        .find(|block| block.heading == "Setup")
        .expect("the guide has no Setup")
        .statements;

    let mut harness = harness.replace("readme!();", &program);
    let mut guide = String::new();
    let mut blocks_under = HashMap::new();
    for block in blocks {
        let line = block.line;
        guide += &format!("\n// docs/FEATURES.md:{line}\n{}", block.items);

        let statements = &block.statements;
        if statements.trim().is_empty() {
            continue;
        }
        guide += &format!("async fn line_{line}() {{\n{setup}{VARIABLES}\n{statements};}}\n");

        let nth = blocks_under.entry(block.heading).or_insert(0);
        *nth += 1;
        let marker = match nth {
            1 => format!("guide!({:?});", block.heading),
            _ => format!("guide!({:?}, {nth});", block.heading),
        };
        let placed = format!("// docs/FEATURES.md:{line}\n{statements}");
        harness = harness.replace(&marker, &placed);
    }

    let left_over = harness.lines().find(|line| line.contains("guide!("));
    assert_eq!(left_over, None, "the guide has no such block");
    harness + &guide
}

#[test]
fn the_code_in_the_documents_compiles_and_does_what_the_text_says() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let readme = fs::read_to_string(root.join("README.md")).unwrap();
    let guide = root.join("docs/FEATURES.md");
    let markdown = fs::read_to_string(&guide).unwrap();
    let harness = fs::read_to_string(root.join("tests/docs/harness.rs")).unwrap();

    let package = Path::new(env!("CARGO_TARGET_TMPDIR")).join("docs");
    fs::create_dir_all(&package).unwrap();
    fs::write(
        package.join("lib.rs"),
        source(&harness, &rust_blocks(&readme), &rust_blocks(&markdown))
            + &format!("\nconst GUIDE: &str = include_str!({guide:?});\n"),
    )
    .unwrap();
    // The build is offline, so `Cargo.toml` has to ask for the same dependency.
    fs::write(
        package.join("Cargo.toml"),
        format!(
            r#"[package]
name = "docs"
edition = "2024"

[lib]
path = "lib.rs"
doctest = false

[dependencies]
smart-leds-trait = "0.3"
strip-sequencer = {{ path = {root:?} }}

[workspace]
"#
        ),
    )
    .unwrap();

    let output = Command::new(env::var_os("CARGO").unwrap())
        .args(["test", "--quiet", "--offline", "--target-dir"])
        .arg(package.join("target"))
        .current_dir(&package)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "the line numbers are those of {}, where a comment above each block names its line in the \
         document\n{}{}",
        package.join("lib.rs").display(),
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout),
    );
}
