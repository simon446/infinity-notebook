//! The page's program (its Python that runs), as far as the paper has to do
//! with it: what the page's script is told to run, and what it hands back.
//! Both cross as JSON, which the script reads and writes by itself.

use serde::{Deserialize, Serialize};

fn no_math(flags: &[bool]) -> bool {
    !flags.iter().any(|flag| *flag)
}

/// What is to be run: the code of the page's blocks, in order, which of them
/// render as math, and the values in its writing (what each is written as).
#[derive(Serialize, Clone, PartialEq, Debug, Default)]
pub struct Program {
    pub cells: Vec<String>,
    #[serde(default, skip_serializing_if = "no_math")]
    pub math: Vec<bool>,
    pub exprs: Vec<String>,
}

/// What came of it.
#[derive(Deserialize, Clone, PartialEq, Debug, Default)]
pub struct Answer {
    /// for each block, in order
    #[serde(default)]
    pub cells: Vec<Cell>,
    /// for each value in the page's writing, in order
    #[serde(default)]
    pub values: Vec<Value>,
}

#[derive(Deserialize, Clone, PartialEq, Debug, Default)]
pub struct Cell {
    /// the controls the block asked for
    #[serde(default)]
    pub controls: Vec<Control>,
    /// what it showed
    #[serde(default)]
    pub out: Vec<Out>,
    /// what went wrong, if something did
    #[serde(default)]
    pub error: Option<String>,
}

/// A control: a slider, a number, some words, a box to tick.
#[derive(Serialize, Deserialize, Clone, PartialEq, Debug, Default)]
pub struct Control {
    /// which of the program's controls it is
    pub index: usize,
    /// slider, number, text or checkbox
    pub kind: String,
    /// the name of the variable it sets
    #[serde(default)]
    pub name: String,
    #[serde(default)]
    pub low: f64,
    #[serde(default)]
    pub high: f64,
    #[serde(default)]
    pub step: f64,
    /// where it is, as it is written
    #[serde(default)]
    pub value: String,
}

#[derive(Deserialize, Clone, PartialEq, Debug)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum Out {
    /// what the block printed
    Text { text: String },
    /// what it showed as Markdown (a table, a sketch, writing)
    Markdown { text: String },
}

#[derive(Deserialize, Clone, PartialEq, Debug, Default)]
pub struct Value {
    /// what it came to
    #[serde(default)]
    pub text: Option<String>,
    /// or why it could not be worked out
    #[serde(default)]
    pub error: Option<String>,
}
