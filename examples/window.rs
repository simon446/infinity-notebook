//! Measures what forgetting the middle of a text costs: how many bits texts
//! take when the model remembers only their first and last tokens.
//!
//!     cargo run --release --example window -- model.bin tokens.txt 16:512 16:256 ...
//!
//! `tokens.txt` has one text per line: a name, then space-separated token ids.
//! Each `first:last` is a window (positions kept at the start, the first being
//! the start-of-text token, and at the end); the whole text is always measured too.

use std::rc::Rc;
use std::time::Instant;

use infinity_notebook::model::{Context, Model, EOS};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let model = Rc::new(Model::new(std::fs::read(&args[1]).unwrap()).unwrap());
    let texts = std::fs::read_to_string(&args[2]).unwrap();
    let mut windows: Vec<Option<(usize, usize)>> = vec![None];
    windows.extend(args[3..].iter().map(|window| {
        let (first, last) = window.split_once(':').unwrap();
        Some((first.parse().unwrap(), last.parse().unwrap()))
    }));
    for line in texts.lines() {
        let mut parts = line.split_whitespace();
        let name = parts.next().unwrap();
        let tokens: Vec<usize> = parts.map(|t| t.parse().unwrap()).collect();
        for window in &windows {
            let start = Instant::now();
            let mut context = Context::new(Rc::clone(&model));
            if let Some((first, last)) = window {
                context.forget_between(*first, *last);
            }
            context.feed(EOS);
            let mut bits = 0.0;
            for &token in &tokens {
                let logits = context.logits();
                let max = logits.iter().cloned().fold(f32::NEG_INFINITY, f32::max) as f64;
                let sum: f64 = logits.iter().map(|&l| (l as f64 - max).exp()).sum();
                bits -= (logits[token] as f64 - max - sum.ln()) / std::f64::consts::LN_2;
                context.feed(token as u32);
            }
            let per_token = start.elapsed().as_secs_f64() * 1000.0 / tokens.len().max(1) as f64;
            println!("{name} {} tokens, window {:?}: {:.0} bits, {:.1} ms per token", tokens.len(), window, bits, per_token);
        }
    }
}
