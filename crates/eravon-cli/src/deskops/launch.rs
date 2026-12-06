use eravon_literals::literals as lit;

pub const E_BACK_EMPTY: &str = "E_BACK_EMPTY";
pub const E_BACK_B64: &str = "E_BACK_B64";
pub const E_BACK_UTF8: &str = "E_BACK_UTF8";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Split {
    pub link: String,
    pub back: Option<Result<String, &'static str>>,
}

pub fn split(text: &str) -> Split {
    let plain = Split { link: text.to_string(), back: None };
    let Some(rest) = text.strip_prefix(lit::PREFIX_LAUNCH) else { return plain };
    let mut parts = rest.split('&');
    let e = parts.next().unwrap_or_default();
    let key = lit::LAUNCH_BACK.trim_start_matches('&');
    let backs: Vec<&str> = parts.filter_map(|p| p.strip_prefix(key)).collect();
    let back = match backs.as_slice() {
        [] => None,
        [b] => Some(back_of(b)),
        _ => return plain,
    };
    Split { link: format!("{}{e}", lit::PREFIX_LINK_SCHEME), back }
}


fn back_of(b: &str) -> Result<String, &'static str> {
    if b.is_empty() {
        return Err(E_BACK_EMPTY);
    }
    let bytes = eravon_terms::form::b64url_decode(b).ok_or(E_BACK_B64)?;
    String::from_utf8(bytes).map_err(|_| E_BACK_UTF8)
}

#[cfg(test)]
mod tests {
    use super::*;

fn launch_of(link: &str, back: Option<&str>) -> Option<String> {
    let e = link.strip_prefix(lit::PREFIX_LINK_SCHEME)?;
    Some(match back {
        Some(b) => format!("{}{e}{}{}", lit::PREFIX_LAUNCH, lit::LAUNCH_BACK, eravon_terms::form::b64url_encode(b.as_bytes())),
        None => format!("{}{e}", lit::PREFIX_LAUNCH),
    })
}

    fn texts() -> Vec<(String, String)> {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../base/eravon-conformance/link-corpus/texts");
        let mut out: Vec<(String, String)> = std::fs::read_dir(&dir)
            .expect("the link corpus texts")
            .flatten()
            .map(|e| (e.file_name().to_string_lossy().into_owned(), std::fs::read_to_string(e.path()).expect("a text")))
            .collect();
        out.sort();
        assert!(out.len() >= 30, "{}", out.len());
        out
    }

    #[test]
    fn every_link_of_the_corpus_wrapped_in_the_call_form_comes_back_byte_for_byte() {
        let back = "https://shop.example/paid?o=7";
        let mut wrapped = 0;
        for (name, text) in texts() {
            let Some(call) = launch_of(&text, Some(back)) else { continue };
            let s = split(&call);
            assert_eq!(s.link, text, "{name}");
            assert_eq!(s.back, Some(Ok(back.to_string())), "{name}");
            let bare = split(&launch_of(&text, None).expect("same prefix"));
            assert_eq!((bare.link.as_str(), bare.back), (text.as_str(), None), "a call form without back is the plain link: {name}");
            wrapped += 1;
        }
        assert!(wrapped >= 10, "{wrapped}");
    }

    #[test]
    fn a_text_not_in_the_call_form_is_left_as_it_is() {
        for (name, text) in texts() {
            assert_eq!(split(&text), Split { link: text.clone(), back: None }, "{name}");
        }
        for other in ["", "eravon://open?e=", "ERAVON://launch?e=AAAA&back=aHR0cHM6Ly9h", "eravon://launchx?e=AAAA", " eravon://launch?e=AAAA&back=aHR0cHM6Ly9h", "eravon://nope?x=1 "] {
            assert_eq!(split(other), Split { link: other.to_string(), back: None }, "{other:?}");
        }
    }

    #[test]
    fn a_bad_return_address_is_named_and_the_link_still_comes_out() {
        let call = |b: &str| format!("{}AAAA{}{b}", lit::PREFIX_LAUNCH, lit::LAUNCH_BACK);
        let link = format!("{}AAAA", lit::PREFIX_LINK_SCHEME);
        assert_eq!(split(&call("")), Split { link: link.clone(), back: Some(Err(E_BACK_EMPTY)) });
        assert_eq!(split(&call("a+b/")), Split { link: link.clone(), back: Some(Err(E_BACK_B64)) });
        assert_eq!(split(&call("A")), Split { link: link.clone(), back: Some(Err(E_BACK_B64)) });
        assert_eq!(split(&call(&eravon_terms::form::b64url_encode(&[0xff, 0xfe]))), Split { link: link.clone(), back: Some(Err(E_BACK_UTF8)) });
        let other = format!("{}AAAA&x=1{}{}&y=2", lit::PREFIX_LAUNCH, lit::LAUNCH_BACK, eravon_terms::form::b64url_encode(b"com.example.shop://paid"));
        assert_eq!(split(&other), Split { link: link.clone(), back: Some(Ok("com.example.shop://paid".into())) }, "unknown parameters are passed over");
        let none = lit::PREFIX_LAUNCH.to_string();
        assert_eq!(split(&none), Split { link: lit::PREFIX_LINK_SCHEME.to_string(), back: None }, "an empty e reads as a link that is no link");
    }

    #[test]
    fn a_return_address_given_twice_makes_the_text_no_call_form() {
        let b = eravon_terms::form::b64url_encode(b"https://shop.example/");
        let twice = format!("{}AAAA{}{b}{}{b}", lit::PREFIX_LAUNCH, lit::LAUNCH_BACK, lit::LAUNCH_BACK);
        assert_eq!(split(&twice), Split { link: twice.clone(), back: None });
    }
}
