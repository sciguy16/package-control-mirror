use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

#[derive(Deserialize, Serialize)]
pub struct Channel {
    pub packages_cache: IndexMap<String, Vec<Package>>,
}

#[derive(Deserialize, Serialize)]
pub struct Package {
    pub name: String,
    pub description: String,
    pub releases: Vec<Release>,
}

#[derive(Deserialize, Serialize)]
pub struct Release {
    pub version: String,
    pub date: String,
    pub url: String,
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn deserialise() {
        const CHANNEL: &str = include_str!("../channel_v3.json");
        let channel = serde_json::from_str::<Channel>(CHANNEL).unwrap();
        assert_eq!(
            channel.packages_cache
                ["http://digitalparticle.in.th/sublime/packages.json"][0]
                .name,
            "DrSync",
        );
    }
}
