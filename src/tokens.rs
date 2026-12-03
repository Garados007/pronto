use lazy_static::lazy_static;
use std::env;
use std::fs::File;
use std::io::{self, BufRead};

type Store = Vec<String>;

lazy_static! {
    static ref STORE: Store = {
        let path = env::var("TOKEN_FILE").expect("Token file not set");
        let file = File::open(path).expect("cannot open token file");
        let store = parse_tokens(io::BufReader::new(file));
        info!("{} servers are authorized", store.len());
        store
    };
}

/// Reads one token per line. Empty lines and lines starting with `#` are skipped.
fn parse_tokens<R: BufRead>(reader: R) -> Store {
    reader
        .lines()
        .filter_map(Result::ok)
        .filter(|x| !x.starts_with('#') && !x.is_empty())
        .collect()
}

pub fn init() {
    info!("Initializing Tokens");
    lazy_static::initialize(&STORE);
}

pub fn has_token(token: &str) -> bool {
    STORE.iter()
        .any(|x| x.as_str() == token)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_tokens_skips_comments_and_empty_lines() {
        let input = "# comment\n\nfirst\r\nsecond\n#another\nthird";
        assert_eq!(parse_tokens(input.as_bytes()), vec!["first", "second", "third"]);
    }

    #[test]
    fn parse_tokens_of_empty_input() {
        assert!(parse_tokens("".as_bytes()).is_empty());
    }

    #[test]
    fn has_token_uses_token_file() {
        crate::test_support::init_env();
        init();
        assert!(has_token(crate::test_support::TEST_TOKEN));
        assert!(!has_token("# a comment"));
        assert!(!has_token("unknown"));
    }
}
