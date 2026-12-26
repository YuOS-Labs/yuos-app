//! Sums as people write them, with units, currencies and dates.

mod rates;

use std::{
    fs,
    path::PathBuf,
    sync::LazyLock,
    time::{Duration, Instant},
};

use fend_core::{Context, ExchangeRateFnV2, ExchangeRateFnV2Options, Interrupt, evaluate_with_interrupt};
use regex::Regex;
use serde_json::{Value, json};
use yuos_sdk::app;
use yuos_tools::{Result, text};

pub const TOOLS: &[&str] = &["calculator.calculate", "calculator.history"];
const KEPT: usize = 200;

pub fn answer(name: &str, args: Value) -> Result<Value> {
    match name {
        "calculator.calculate" => calculate(args["expression"].as_str().unwrap_or_default()),
        "calculator.history" => Ok(json!({ "entries": history()? })),
        // Only the window keeps what the owner worked out.
        "history.keep" => {
            let entries = args["entries"].as_array().ok_or("entries is a list")?;
            let last = &entries[entries.len().saturating_sub(KEPT)..];
            fs::write(file()?, json!(last).to_string()).map_err(text)?;
            Ok(Value::Null)
        }
        _ => Err(format!("There is no {name}.")),
    }
}

fn file() -> Result<PathBuf> {
    Ok(app::data_dir().map_err(text)?.join("history.json"))
}

fn history() -> Result<Value> {
    let kept = fs::read(file()?).unwrap_or_default();
    Ok(serde_json::from_slice(&kept).unwrap_or_else(|_| json!([])))
}

struct Rates;

impl ExchangeRateFnV2 for Rates {
    fn relative_to_base_currency(
        &self,
        currency: &str,
        _: &ExchangeRateFnV2Options,
    ) -> std::result::Result<f64, Box<dyn std::error::Error + Send + Sync + 'static>> {
        Ok(rates::of(currency)?)
    }
}

/// A sum may be so large that it would take forever.
struct Until(Instant);

impl Interrupt for Until {
    fn should_interrupt(&self) -> bool {
        Instant::now() > self.0
    }
}

fn calculate(expression: &str) -> Result<Value> {
    let mut context = Context::new();
    context.set_exchange_rate_handler_v2(Rates);
    let until = Until(Instant::now() + Duration::from_secs(3));
    let result = evaluate_with_interrupt(&understood(expression), &mut context, &until)
        .map_err(|error| if error == "interrupted" { "That takes too long to work out.".into() } else { error })?;
    let shown = result.get_main_result();
    let exact = !shown.starts_with("approx. ");
    Ok(json!({ "expression": expression, "result": shown.trim_start_matches("approx. "), "exact": exact }))
}

/// What people write and the engine doesn't know, in its words.
fn understood(expression: &str) -> String {
    static WORDS: LazyLock<Vec<(Regex, &str)>> = LazyLock::new(|| {
        [
            (r"√\s*", "sqrt "),
            (r"[，,](\d{3})\b", "$1"),
            (r"（", "("),
            (r"）", ")"),
            (r"(?i)([\d.]+)\s*%\s*off\s+(.+)$", "($2) * (100 - $1)%"),
            (r"(?i)\b(\d+)\s*(?:ft|feet|foot)\s*([\d.]+)\s*(?:in|inch|inches)\b", "$1'$2\""),
            (r"(?i)\b(sin|cos|tan)\s*([\d.]+)\s*(?:deg|degrees|°)", "$1($2°)"),
            // On a calculator, 100 + 10% is 110.
            (r"^(.*[\d)])\s*([+−-])\s*([\d.]+)\s*%$", "($1) * (100 $2 $3)%"),
            (r"(?i)%\s*of\b", "/100 *"),
            (r"%", "/100"),
        ]
        .map(|(pattern, words)| (Regex::new(pattern).expect("a valid pattern"), words))
        .into()
    });
    let said = expression.trim().trim_end_matches('=').to_owned();
    WORDS.iter().fold(said, |said, (pattern, words)| pattern.replace_all(&said, *words).into_owned())
}
