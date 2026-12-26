//! Ad and tracker blocking. The rules are handed to the engine as a declarative extension, so
//! it matches them itself: no request waits for this process.
//!
//! shortcut: a short hand-made list of the big ad networks, not EasyList; when it is not
//! enough, convert a full list to the same rule format.

use std::{fs, io, path::{Path, PathBuf}};

pub const NAME: &str = "HASTE Scudo";

const HOSTS: &[&str] = &[
    // Ads
    "2mdn.net", "adform.net", "adnxs.com", "adroll.com", "ads-twitter.com", "adsafeprotected.com",
    "adsrvr.org", "adsymptotic.com", "adtechus.com", "adthrive.com", "advertising.com",
    "amazon-adsystem.com", "bidswitch.net", "bidr.io", "casalemedia.com", "contextweb.com",
    "criteo.com", "criteo.net", "doubleclick.net", "doubleverify.com", "emxdgt.com", "exoclick.com",
    "gumgum.com", "googleadservices.com", "googlesyndication.com", "indexww.com", "lijit.com",
    "media.net", "mgid.com", "moatads.com", "onetag-sys.com", "openx.net", "outbrain.com",
    "popads.net", "propellerads.com", "pubmatic.com", "quantserve.com", "revcontent.com",
    "rubiconproject.com", "serving-sys.com", "sharethrough.com", "smaato.net", "smartadserver.com",
    "sonobi.com", "spotxchange.com", "stackadapt.com", "taboola.com", "teads.tv", "tribalfusion.com",
    "triplelift.com", "turn.com", "yieldmo.com", "zedo.com", "33across.com", "3lift.com",
    "adcolony.com", "applovin.com", "seedtag.com", "clickio.com", "4dex.io", "a-mo.net", "adhese.com",
    // Trackers
    "agkn.com", "bluekai.com", "bounceexchange.com", "branch.io", "chartbeat.com", "chartbeat.net",
    "clarity.ms", "comscore.com", "crazyegg.com", "crwdcntrl.net", "demdex.net", "everesttech.net",
    "exelator.com", "eyeota.net", "fullstory.com", "google-analytics.com", "heapanalytics.com",
    "hotjar.com", "id5-sync.com", "imrworldwide.com", "krxd.net", "liadm.com", "mathtag.com",
    "mixpanel.com", "mouseflow.com", "mxpnl.com", "ml314.com", "nr-data.net", "omtrdc.net",
    "permutive.com", "quantcount.com", "rlcdn.com", "scorecardresearch.com", "segment.io",
    "sitescout.com", "tapad.com", "tremorhub.com", "zemanta.com", "zeotap.com", "webtrekk.net",
];

/// Writes the extension into `dir` when it is missing or from another version.
pub fn write(dir: &Path) -> io::Result<PathBuf> {
    let dir = dir.join("scudo");
    let manifest = serde_json::json!({
        "manifest_version": 3, "name": NAME, "version": env!("CARGO_PKG_VERSION"),
        "permissions": ["declarativeNetRequest"],
        "declarative_net_request": { "rule_resources": [{ "id": "hosts", "enabled": true, "path": "rules.json" }] },
    })
    .to_string();
    let rules = rules().to_string();
    for (name, text) in [("rules.json", rules), ("manifest.json", manifest)] {
        let path = dir.join(name);
        if fs::read_to_string(&path).ok().as_deref() != Some(text.as_str()) {
            fs::create_dir_all(&dir)?;
            crate::store::write_whole(&path, text.as_bytes())?;
        }
    }
    Ok(dir)
}

fn rules() -> serde_json::Value {
    serde_json::json!([{
        "id": 1, "priority": 1, "action": { "type": "block" },
        "condition": {
            "requestDomains": HOSTS,
            // Opening one of these sites on purpose still works.
            "domainType": "thirdParty",
            "resourceTypes": ["sub_frame", "script", "image", "xmlhttprequest", "ping", "media", "font", "stylesheet", "websocket", "other"],
        },
    }])
}

#[cfg(test)]
mod tests {
    #[test]
    fn hosts_are_plain_and_listed_once() {
        let mut seen = std::collections::HashSet::new();
        for h in super::HOSTS {
            assert!(h.contains('.') && h.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b".-".contains(&b)), "{h}");
            assert!(seen.insert(h), "{h} is there twice");
        }
    }
}
