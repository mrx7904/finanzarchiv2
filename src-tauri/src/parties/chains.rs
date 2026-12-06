//! The chains whose stores a bank prints each with its owner or its place: all are one party.

use rusqlite::{Connection, params};

/// The chain of a shop's name (lower case, as `shop_name` gives it).
pub fn chain_of(shop: &str) -> Option<&'static Chain> {
    let starts = |word: &str| {
        shop.strip_prefix(word).is_some_and(|rest| {
            word.ends_with(' ')
                || rest
                    .chars()
                    .next()
                    .is_none_or(|next| !next.is_alphanumeric())
        })
    };
    CHAINS.iter().find(|one| {
        one.words.iter().any(|word| starts(word)) && !one.except.iter().any(|word| starts(word))
    })
}

/// Names the party of a chain by the chain, unless the owner named it. Once at each start,
/// after `refold` merged the chain's stores. Returns how many were named.
pub fn name_chains(conn: &Connection) -> rusqlite::Result<usize> {
    let mut named = 0;
    for one in CHAINS {
        let parties: Vec<(i64, String)> = conn
            .prepare(
                "SELECT DISTINCT p.id, p.name FROM parties p JOIN party_aliases a ON a.party_id = p.id
                 WHERE a.folded = ?1 AND p.name <> ?2",
            )?
            .query_map(params![one.key, one.name], |row| {
                Ok((row.get(0)?, row.get(1)?))
            })?
            .collect::<rusqlite::Result<_>>()?;
        for (party, name) in parties {
            if super::near::named_by_app(conn, party, &name)? {
                named += conn.execute(
                    "UPDATE parties SET name = ?2 WHERE id = ?1",
                    params![party, one.name],
                )?;
            }
        }
    }
    Ok(named)
}

/// A chain whose stores a bank prints with their owner or place: every spelling that starts with
/// one of its words is the chain, unless it starts with one of its other businesses.
pub struct Chain {
    pub key: &'static str,
    pub name: &'static str,
    words: &'static [&'static str],
    except: &'static [&'static str],
}

const fn chain(
    key: &'static str,
    name: &'static str,
    words: &'static [&'static str],
    except: &'static [&'static str],
) -> Chain {
    Chain {
        key,
        name,
        words,
        except,
    }
}

/// The chains, by the words a bank starts their spellings with (lower case, card words and store
/// numbers already left out).
pub const CHAINS: &[Chain] = &[
    chain("rewe", "REWE", &["rewe"], &[]),
    chain("edeka", "EDEKA", &["edeka"], &[]),
    chain("aldi", "ALDI", &["aldi"], &["aldi talk"]),
    chain("lidl", "Lidl", &["lidl"], &["lidl connect"]),
    chain("kaufland", "Kaufland", &["kaufland"], &[]),
    chain(
        "penny",
        "PENNY",
        &["penny markt", "penny-markt", "penny sagt"],
        &[],
    ),
    chain("netto", "Netto", &["netto marken", "netto filiale"], &[]),
    chain(
        "mcdonalds",
        "McDonald's",
        &["mcdonalds", "mcdonald's", "mc donalds", "mcdonald"],
        &[],
    ),
    chain(
        "burgerking",
        "Burger King",
        &["burger king", "burgerking"],
        &[],
    ),
    chain("kfc", "KFC", &["kfc"], &[]),
    chain(
        "dm",
        "dm-drogerie markt",
        &[
            "dm drogerie",
            "dm-drogerie",
            "dm drogeriemarkt",
            "dm-drogeriemarkt",
        ],
        &[],
    ),
    chain("rossmann", "Rossmann", &["rossmann"], &[]),
    chain("cineplex", "Cineplex", &["cineplex"], &[]),
    chain("spotify", "Spotify", &["spotify"], &[]),
    chain("netflix", "Netflix", &["netflix"], &[]),
    chain(
        "amazon",
        "Amazon",
        &[
            "amazon eu",
            "amazon payments",
            "amzn mktp",
            "amazon.de",
            "amazon de ",
        ],
        &[],
    ),
    chain(
        "amazondigital",
        "Amazon Digital",
        &["amazon digital", "amazon media"],
        &[],
    ),
    chain("paypal", "PayPal", &["paypal"], &[]),
    chain(
        "deutschebahn",
        "Deutsche Bahn",
        &["db vertrieb", "db fernverkehr", "db regio", "deutsche bahn"],
        &[],
    ),
    chain(
        "appleservices",
        "Apple Services",
        &[
            "apple services",
            "apple.com bill",
            "apple.com/bill",
            "itunes",
        ],
        &[],
    ),
    chain("hm", "H&M", &["h+m", "h&m"], &[]),
    chain(
        "peekcloppenburg",
        "Peek & Cloppenburg",
        &[
            "p+c",
            "p&c",
            "peek & cloppenburg",
            "peek und cloppenburg",
            "peek&cloppenburg",
        ],
        &[],
    ),
    chain(
        "steam",
        "Steam",
        &[
            "steam games",
            "steampowered",
            "www.steampowered",
            "valve co",
        ],
        &[],
    ),
    chain("aral", "Aral", &["aral"], &[]),
    chain("shell", "Shell", &["shell"], &[]),
    chain("esso", "Esso", &["esso"], &[]),
];
