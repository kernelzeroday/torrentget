use scraper::{Html, Selector};
use std::env;
use std::time::Duration;

const BASE_URL: &str = "https://www.torrentdownload.info";

struct Torrent {
    title: String,
    hash: String,
    category: String,
    date: String,
    size: String,
    seeds: String,
    leechers: String,
}

fn http_client() -> reqwest::blocking::Client {
    reqwest::blocking::Client::builder()
        .user_agent("Mozilla/5.0")
        .timeout(Duration::from_secs(10))
        .build()
        .unwrap()
}

fn search(query: &str) -> Vec<Torrent> {
    let client = http_client();
    let url = format!("{}/search?q={}", BASE_URL, urlencoding::encode(query));
    let body = client
        .get(&url)
        .send()
        .expect("request failed")
        .text()
        .expect("response not text");

    let doc = Html::parse_document(&body);
    let row_sel = Selector::parse("tr").unwrap();
    let link_sel = Selector::parse("div.tt-name a[href]").unwrap();
    let cat_sel = Selector::parse("div.tt-name span.smallish").unwrap();
    let td_sel = Selector::parse("td").unwrap();

    let results: Vec<Torrent> = doc
        .select(&row_sel)
        .filter_map(|row| {
            let link = row.select(&link_sel).next()?;
            let href = link.value().attr("href")?;

            let parts: Vec<&str> = href.trim_start_matches('/').splitn(2, '/').collect();
            if parts.len() != 2
                || parts[0].len() != 40
                || !parts[0].chars().all(|c| c.is_ascii_hexdigit())
            {
                return None;
            }

            let hash = parts[0].to_uppercase();
            let title = link.text().collect::<String>().trim().to_string();
            let category = row
                .select(&cat_sel)
                .next()
                .map(|el| el.text().collect::<String>().replace("»", "").trim().to_string())
                .unwrap_or_default();

            let tds: Vec<_> = row.select(&td_sel).collect();
            let td_text =
                |i: usize| tds.get(i).map(|t| t.text().collect::<String>()).unwrap_or_default();
            let date = td_text(1);
            let size = td_text(2);
            let seeds = td_text(3);
            let leechers = td_text(4);

            Some(Torrent { title, hash, category, date, size, seeds, leechers })
        })
        .collect();

    results
}

fn magnet(t: &Torrent) -> String {
    format!(
        "magnet:?xt=urn:btih:{}&dn={}",
        t.hash,
        urlencoding::encode(&t.title)
    )
}

fn torrent_url(t: &Torrent) -> String {
    format!(
        "https://itorrents.net/torrent/{}.torrent?title={}",
        t.hash,
        urlencoding::encode(&t.title)
    )
}

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!("Usage: torrentget <query> [--torrent]");
        std::process::exit(1);
    }

    let use_torrent = args.iter().any(|a| a == "--torrent");
    let query = args[1..]
        .iter()
        .filter(|a| !a.starts_with("--"))
        .cloned()
        .collect::<Vec<_>>()
        .join(" ");

    let results = search(&query);
    if results.is_empty() {
        eprintln!("No results found for: {query}");
        std::process::exit(1);
    }

    for (i, t) in results.iter().enumerate() {
        let link = if use_torrent { torrent_url(t) } else { magnet(t) };
        println!("{}. {}", i + 1, t.title);
        let mut meta = Vec::new();
        let size = t.size.trim();
        let date = t.date.trim();
        let seeds = t.seeds.trim();
        let leechers = t.leechers.trim();
        let category = t.category.trim();
        if !size.is_empty() { meta.push(size.to_string()); }
        if !date.is_empty() { meta.push(date.to_string()); }
        if !seeds.is_empty() { meta.push(format!("{seeds} seeds")); }
        if !leechers.is_empty() { meta.push(format!("{leechers} leech")); }
        if !category.is_empty() { meta.push(format!("[{category}]")); }
        if !meta.is_empty() {
            println!("   {}", meta.join(" · "));
        }
        println!("{}\n", link);
    }
}
