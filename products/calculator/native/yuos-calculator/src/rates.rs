//! The rates the European Central Bank sets every working day.

use std::{
    collections::HashMap,
    fs,
    sync::Mutex,
    time::{Duration, SystemTime},
};

use yuos_sdk::app;
use yuos_tools::{Result, text};

const ADDRESS: &str = "https://www.ecb.europa.eu/stats/eurofxref/eurofxref-daily.xml";
const FRESH: Duration = Duration::from_secs(6 * 60 * 60);

type Table = HashMap<String, f64>;

static READ: Mutex<Option<(SystemTime, Table)>> = Mutex::new(None);

/// How much of a currency one euro is.
pub fn of(currency: &str) -> Result<f64> {
    let mut read = READ.lock().map_err(text)?;
    if read.as_ref().is_none_or(|(at, _)| at.elapsed().is_ok_and(|age| age > FRESH)) {
        *read = Some((SystemTime::now(), table()?));
    }
    let table = &read.as_ref().ok_or("There are no exchange rates.")?.1;
    table.get(&currency.to_uppercase()).copied().ok_or_else(|| format!("There is no exchange rate for {currency}."))
}

fn table() -> Result<Table> {
    let kept = app::data_dir().map_err(text)?.join("rates.xml");
    let age = fs::metadata(&kept).and_then(|file| file.modified()).ok().and_then(|at| at.elapsed().ok());
    if age.is_none_or(|age| age > FRESH) {
        let answer = ureq::get(ADDRESS).call().map_err(text);
        match answer.and_then(|mut answer| answer.body_mut().read_to_string().map_err(text)) {
            Ok(page) => fs::write(&kept, page).map_err(text)?,
            // The last known rates are better than none.
            Err(_) if age.is_some() => {}
            Err(_) => return Err("Exchange rates need the internet the first time.".into()),
        }
    }
    let page = fs::read_to_string(kept).map_err(text)?;
    let rate = |part: &str| {
        let (currency, rest) = part.split_once('\'')?;
        let rate = rest.split_once("rate='")?.1.split_once('\'')?.0;
        Some((currency.to_owned(), rate.parse().ok()?))
    };
    let mut table: Table = page.split("currency='").skip(1).filter_map(rate).collect();
    table.insert("EUR".into(), 1.0);
    Ok(table)
}
