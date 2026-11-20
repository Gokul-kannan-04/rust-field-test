use std::collections::HashMap;

pub struct ServiceConfig {
    pub endpoint: String,
    pub timeout_ms: u64,
    pub retries: u32,
    pub allowed_ips: Vec<String>,
}

pub struct PacketProcessor {
    pub config: ServiceConfig,
    pub stats: HashMap<String, u64>,
}

impl PacketProcessor {
    // Naive constructor: takes &ServiceConfig, clones everything, no validation
    pub fn new(config: &ServiceConfig) -> PacketProcessor {
        PacketProcessor {
            config: ServiceConfig {
                endpoint: config.endpoint.clone(),
                timeout_ms: config.timeout_ms,
                retries: config.retries,
                allowed_ips: config.allowed_ips.clone(),
            },
            stats: HashMap::new(),
        }
    }

    // Naive processing: takes &String, clones repeatedly, unwrap on parse
    pub fn process_packet(&mut self, source_ip: &String, raw_payload: &String) -> String {
        let header_val: u32 = raw_payload.split(':').next().unwrap().parse().unwrap();

        let ip_key = source_ip.clone();
        let current_count = self.stats.get(&ip_key).copied().unwrap_or(0);
        self.stats.insert(ip_key.clone(), current_count + 1);

        let host = self.config.endpoint.split("://").nth(1).unwrap();
        format!("{}:{}:{}", host, header_val, ip_key)
    }

    // Naive getter: returns clone of internal Vec instead of slice
    pub fn get_allowed_ips(&self) -> Vec<String> {
        self.config.allowed_ips.clone()
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[should_panic(expected = "called `Option::unwrap()` on a `None` value")]
    fn test_naive_panics_on_malformed_endpoint() {
        let config = ServiceConfig {
            endpoint: "invalid-endpoint".to_string(),
            timeout_ms: 1000,
            retries: 3,
            allowed_ips: vec!["127.0.0.1".to_string()],
        };
        let mut processor = PacketProcessor::new(&config);
        processor.process_packet(&"127.0.0.1".to_string(), &"100:payload".to_string());
    }

    #[test]
    #[should_panic(expected = "called `Result::unwrap()` on an `Err` value")]
    fn test_naive_panics_on_malformed_header() {
        let config = ServiceConfig {
            endpoint: "tcp://localhost".to_string(),
            timeout_ms: 1000,
            retries: 3,
            allowed_ips: vec!["127.0.0.1".to_string()],
        };
        let mut processor = PacketProcessor::new(&config);
        processor.process_packet(
            &"127.0.0.1".to_string(),
            &"not_a_number:payload".to_string(),
        );
    }
}
