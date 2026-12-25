use serde_json::{Value, json};

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Action {
    Point { label: String, explanation: String },
    Click { label: String },
    Search { query: String, visible: bool },
    Scroll(&'static str),
    OpenSite(String),
    SwitchTab(u32),
    HandOff { label: String, explanation: String },
}

pub(super) fn site_url(address: &str) -> Option<String> {
    if address
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
    {
        return None;
    }
    let explicit = address.split_once("://").is_some();
    let url = if explicit {
        url::Url::parse(address).ok()?
    } else {
        if address.starts_with('/') {
            return None;
        }
        url::Url::parse(&format!("https://{address}")).ok()?
    };
    if !matches!(url.scheme(), "http" | "https")
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return None;
    }
    let host = url.host()?;
    if !explicit {
        let url::Host::Domain(domain) = host else {
            return None;
        };
        let (_, suffix) = domain.rsplit_once('.')?;
        if suffix.len() < 2
            || !suffix.as_bytes()[0].is_ascii_alphabetic()
            || domain.split('.').any(|part| {
                part.is_empty()
                    || part.starts_with('-')
                    || part.ends_with('-')
                    || !part
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
            })
        {
            return None;
        }
    }
    Some(url.into())
}

pub(super) fn navigation_target(prompt: &str) -> Option<&str> {
    let prompt = prompt.trim();
    let lower = prompt.to_ascii_lowercase();
    let lead = [
        "can you please ",
        "could you please ",
        "can you ",
        "could you ",
        "please ",
    ]
    .into_iter()
    .find(|lead| lower.starts_with(lead))
    .unwrap_or("");
    let command = &lower[lead.len()..];
    let verb = [
        "navigate to ",
        "browse to ",
        "open up ",
        "open ",
        "go to ",
        "take me to ",
        "visit ",
    ]
    .into_iter()
    .find(|verb| command.starts_with(verb))?;
    let from = lead.len() + verb.len();
    let destination = ["the website ", "the site ", "the url "]
        .into_iter()
        .find(|prefix| lower[from..].starts_with(prefix))
        .map_or(from, |prefix| from + prefix.len());
    Some(prompt[destination..].trim_start())
}

pub(super) fn requested_site(prompt: &str) -> Option<String> {
    let prompt = prompt.trim();
    let address = match navigation_target(prompt) {
        Some(target) => target.split_whitespace().next()?,
        None if !prompt.chars().any(char::is_whitespace) => prompt,
        None => return None,
    };
    site_url(
        address
            .trim_start_matches(['<', '`'])
            .trim_end_matches(['>', '`', ',', '.', '?']),
    )
}

pub(super) fn tools() -> Vec<Value> {
    let text = json!({"type":"string"});
    let point = json!({"label":text,"explanation":text});
    [
        ("point_at", "Point Airspace’s avatar at visible text, a heading, link, or button. Supply the exact label and one short explanatory sentence.", point.clone(), vec!["label","explanation"]),
        ("google_search", "Search Google. Set visible to true only when the user asks to see or open the search; otherwise search in the background to gather information.", json!({"query":text,"visible":{"type":"boolean"}}), vec!["query","visible"]),
        ("click_element", "Click a visible link or button with the exact supplied label. Do not use for sign-in, purchases, submission, or personal information.", json!({"label":text}), vec!["label"]),
        ("scroll_page", "Scroll the active page in the requested direction.", json!({"direction":{"type":"string","enum":["up","down","top","bottom"]}}), vec!["direction"]),
        ("open_site", "Open a web address in a new tab. Supply the full HTTP or HTTPS address.", json!({"url":text}), vec!["url"]),
        ("switch_tab", "Switch to one of the supplied tab IDs.", json!({"id":{"type":"integer"}}), vec!["id"]),
        ("hand_off", "Hand back control for sign-in, payments, personal data, or submission. Supply the exact label if known and a short explanation. This only offers guidance.", point, vec!["label","explanation"]),
    ].into_iter().map(|(name, description, properties, required)| json!({
        "type":"function",
        "function":{"name":name,"description":description,"parameters":{
            "type":"object","properties":properties,"required":required,"additionalProperties":false
        }}
    })).collect()
}

pub(super) fn proposal(calls: &[Value]) -> Option<Action> {
    let [call] = calls else { return None };
    if call["type"] != "function" {
        return None;
    }
    let function = &call["function"];
    let raw = function["arguments"]
        .as_str()
        .filter(|args| args.len() <= 4096)?;
    let args: Value = serde_json::from_str(raw).ok()?;
    let text = |key: &str, max: usize| {
        args[key]
            .as_str()
            .map(str::trim)
            .filter(|s| s.len() <= max && !s.chars().any(char::is_control))
            .map(str::to_owned)
    };
    match function["name"].as_str()? {
        "point_at" => Some(Action::Point {
            label: text("label", 160).filter(|label| !label.is_empty())?,
            explanation: text("explanation", 400)?,
        }),
        "google_search" => Some(Action::Search {
            query: text("query", 300).filter(|s| !s.is_empty())?,
            visible: args["visible"].as_bool()?,
        }),
        "click_element" => Some(Action::Click {
            label: text("label", 160).filter(|label| !label.is_empty())?,
        }),
        "hand_off" => Some(Action::HandOff {
            label: text("label", 160)?,
            explanation: text("explanation", 400)?,
        }),
        "scroll_page" => Some(Action::Scroll(match args["direction"].as_str()? {
            "up" => "up",
            "down" => "down",
            "top" => "top",
            "bottom" => "bottom",
            _ => return None,
        })),
        "open_site" => Some(Action::OpenSite(text("url", 2048)?)),
        "switch_tab" => Some(Action::SwitchTab(u32::try_from(args["id"].as_u64()?).ok()?)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_model_can_propose_a_public_address_without_credentials() {
        let call = json!({"type":"function","function":{"name":"open_site",
            "arguments":"{\"url\":\"https://www.automationexercise.com/\"}"}});
        let Some(Action::OpenSite(address)) = proposal(&[call]) else {
            panic!("expected navigation");
        };
        assert_eq!(
            site_url(&address).as_deref(),
            Some("https://www.automationexercise.com/")
        );
        assert_eq!(site_url("https://untrusted@example.org"), None);
        assert_eq!(site_url("file:///C:/"), None);
        for request in [
            "open labs.parallaxstudios.xyz",
            "Could you open up labs.parallaxstudios.xyz for me?",
            "labs.parallaxstudios.xyz",
        ] {
            assert_eq!(
                requested_site(request).as_deref(),
                Some("https://labs.parallaxstudios.xyz/")
            );
        }
        assert_eq!(
            requested_site("Take me to example.org/docs").as_deref(),
            Some("https://example.org/docs")
        );
        assert_eq!(requested_site("open the settings"), None);
        assert_eq!(requested_site("open //example.com"), None);
        assert_eq!(site_url("https://user:password@example.org"), None);
        assert_eq!(site_url("javascript:alert(1)"), None);
        assert_eq!(
            requested_site("Can you navigate to https://www.automationexercise.com/, create an account and place an order?").as_deref(),
            Some("https://www.automationexercise.com/")
        );
        assert_eq!(
            requested_site("Explain why opening https://example.org/ failed."),
            None
        );
    }

    #[test]
    fn search_requires_a_query_and_visibility() {
        let search = |arguments| json!({"type":"function","function":{"name":"google_search","arguments":arguments}});
        assert_eq!(
            proposal(&[search(r#"{"query":"weather","visible":false}"#)]),
            Some(Action::Search {
                query: "weather".into(),
                visible: false
            })
        );
        assert_eq!(proposal(&[search(r#"{"query":"weather"}"#)]), None);
        assert_eq!(proposal(&[search(r#"{"query":"","visible":true}"#)]), None);
    }

    #[test]
    fn model_can_only_propose_a_single_known_action() {
        let call = json!({"type":"function","function":{"name":"scroll_page","arguments":"{\"direction\":\"down\"}"}});
        assert_eq!(proposal(&[call.clone()]), Some(Action::Scroll("down")));
        assert_eq!(proposal(&[call.clone(), call]), None);
        assert_eq!(
            proposal(&[json!({"type":"function","function":{"name":"click","arguments":"{}"}})]),
            None
        );
        assert_eq!(
            proposal(&[
                json!({"type":"function","function":{"name":"scroll_page","arguments":"{\"direction\":\"javascript:alert(1)\"}"}})
            ]),
            None
        );
    }
}
