//! Ad and tracker blocking. The engine is given these hosts as filters and matches them itself:
//! only a request it is going to refuse ever comes back to this process.
//!
//! shortcut: a short hand-made list of the big ad networks, not EasyList; when it is not
//! enough, read a full list and match it in `blocks`.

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

/// One filter per host, covering its subdomains too.
pub fn filters() -> impl Iterator<Item = String> {
    HOSTS.iter().flat_map(|h| [format!("*://{h}/*"), format!("*://*.{h}/*")])
}

/// Whether `url` belongs to one of the hosts; the filters alone could match text in a query.
pub fn blocks(url: &str) -> bool {
    let host = crate::rules::host(url);
    HOSTS.iter().any(|h| host.strip_suffix(h).is_some_and(|rest| rest.is_empty() || rest.ends_with('.')))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_are_plain_and_listed_once() {
        let mut seen = std::collections::HashSet::new();
        for h in HOSTS {
            assert!(h.contains('.') && h.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b".-".contains(&b)), "{h}");
            assert!(seen.insert(h), "{h} is there twice");
        }
    }

    #[test]
    fn only_the_host_counts() {
        assert!(blocks("https://doubleclick.net/x") && blocks("https://a.b.doubleclick.net:443/x"));
        assert!(!blocks("https://notdoubleclick.net/") && !blocks("https://haste.it/?u=https://a.doubleclick.net/"));
        assert!(!blocks("https://doubleclick.net.haste.it/") && !blocks("https://haste.it@x.it/"));
    }
}
