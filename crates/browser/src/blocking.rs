//! Trackers and ads kept from loading: a list of the hosts that serve them
//! on others' pages, made into the content blocker's rules WebKit (and
//! Safari) read — each host's requests from a page of another site
//! blocked. The browser's settings turn it off.

use std::fmt::Write as _;

/// The hosts that follow people across sites, or show ads on them: the
/// largest of the networks known for it.
const HOSTS: &[&str] = &[
    "doubleclick.net",
    "googlesyndication.com",
    "googleadservices.com",
    "google-analytics.com",
    "googletagmanager.com",
    "googletagservices.com",
    "adservice.google.com",
    "connect.facebook.net",
    "analytics.twitter.com",
    "ads-twitter.com",
    "bat.bing.com",
    "scorecardresearch.com",
    "quantserve.com",
    "taboola.com",
    "outbrain.com",
    "criteo.com",
    "criteo.net",
    "adnxs.com",
    "rubiconproject.com",
    "pubmatic.com",
    "openx.net",
    "amazon-adsystem.com",
    "hotjar.com",
    "mixpanel.com",
    "chartbeat.com",
    "moatads.com",
    "mc.yandex.ru",
    "an.yandex.ru",
    "top-fwz1.mail.ru",
    "ad.mail.ru",
    "adfox.ru",
    "adriver.ru",
    "mediavine.com",
    "smartadserver.com",
    "teads.tv",
    "yieldmo.com",
    "zemanta.com",
    "adform.net",
    "casalemedia.com",
    "sharethrough.com",
];

/// The rules, as WebKit's content blocker reads them: each host, and
/// every host under it, blocked where a page of another site asks for it.
#[must_use]
pub fn rules() -> String {
    let mut rules = String::from("[");
    for (place, host) in HOSTS.iter().enumerate() {
        let pattern = host.replace('.', "\\\\.");
        if place > 0 {
            rules.push(',');
        }
        let _ = write!(
            rules,
            r#"{{"trigger":{{"url-filter":"^https?://([^/]*\\.)?{pattern}[:/]","load-type":["third-party"]}},"action":{{"type":"block"}}}}"#
        );
    }
    rules.push(']');
    rules
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_host_is_a_rule_of_valid_json_its_dots_escaped() {
        let rules: serde_json::Value = serde_json::from_str(&rules()).unwrap();
        let rules = rules.as_array().unwrap();
        assert_eq!(rules.len(), HOSTS.len());
        let filter = rules[0]["trigger"]["url-filter"].as_str().unwrap();
        assert_eq!(filter, r"^https?://([^/]*\.)?doubleclick\.net[:/]");
        assert_eq!(rules[0]["action"]["type"], "block");
    }
}
