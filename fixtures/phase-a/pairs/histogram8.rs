use serde::{Deserialize, Serialize};

#[derive(Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Histogram8 {
    pub channel: u8,
    #[serde(with = "bins")]
    pub bins: [u8; 256],
}

mod bins {
    use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

    pub fn serialize<S: Serializer>(bins: &[u8; 256], serializer: S) -> Result<S::Ok, S::Error> {
        bins.as_slice().serialize(serializer)
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<[u8; 256], D::Error> {
        Vec::<u8>::deserialize(deserializer)?
            .try_into()
            .map_err(|bins: Vec<u8>| D::Error::invalid_length(bins.len(), &"exactly 256 byte bins"))
    }
}
