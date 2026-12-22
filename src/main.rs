use kum::{parse_input, run_script};

const INPUT: &str = "\
Ada 320 'systems engineer'
Lin 510 'data scientist'
Sam 275 'product designer'
Mina 720 'software engineer'
Noor 410 'research scientist'
";

const SCRIPT: &str = "#1 > 400 ?-> { $print #0 }";

fn main() {
    let table = parse_input(INPUT).expect("the sample input is valid");
    println!("Input rows (name, number, description):");
    for row in &table.rows {
        println!("  {}", row.join(" | "));
    }

    println!("\nScript: {SCRIPT}");
    println!("Matching names:");
    let result = run_script(SCRIPT, INPUT).expect("the sample script is valid");
    for line in result.output {
        println!("  {line}");
    }
}
