//! Production-grade packet processing service implementing pro-level Rust API guidelines.

use std::collections::HashMap;
use thiserror::Error;

/// Structured domain error enum eliminating all panics and unwrap invocations.
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ProcessorError {
    #[error("invalid endpoint URL format: '{0}' (expected 'scheme://host')")]
    InvalidEndpoint(String),

    #[error("malformed packet header: '{0}'")]
    MalformedHeader(String),

    #[error("packet header sequence id '{0}' is not a valid u32 integer")]
    InvalidHeaderNumber(String),

    #[error("source IP '{0}' is not in the allowed access list")]
    IpNotAllowed(String),
}

/// Immutable, validated service configuration.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServiceConfig {
    endpoint: String,
    timeout_ms: u64,
    retries: u32,
    allowed_ips: Vec<String>,
}

impl ServiceConfig {
    /// Constructs and validates a new [`ServiceConfig`].
    ///
    /// # Errors
    /// Returns [`ProcessorError::InvalidEndpoint`] if the endpoint does not contain `://`.
    pub fn new(
        endpoint: impl Into<String>,
        timeout_ms: u64,
        retries: u32,
        allowed_ips: Vec<String>,
    ) -> Result<Self, ProcessorError> {
        let ep = endpoint.into();
        if !ep.contains("://") {
            return Err(ProcessorError::InvalidEndpoint(ep));
        }

        Ok(Self {
            endpoint: ep,
            timeout_ms,
            retries,
            allowed_ips,
        })
    }

    /// Returns the endpoint string slice.
    #[must_use]
    pub fn endpoint(&self) -> &str {
        &self.endpoint
    }

    /// Returns the configured timeout in milliseconds.
    #[must_use]
    pub fn timeout_ms(&self) -> u64 {
        self.timeout_ms
    }

    /// Returns the configured retry count.
    #[must_use]
    pub fn retries(&self) -> u32 {
        self.retries
    }

    /// Returns a borrowed slice of allowed IP addresses without heap cloning.
    #[must_use]
    pub fn allowed_ips(&self) -> &[String] {
        &self.allowed_ips
    }
}

/// State-tracking packet processor with zero unwrap invariants and optimized allocations.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PacketProcessor {
    config: Option<ServiceConfig>,
    stats: HashMap<String, u64>,
}

impl PacketProcessor {
    /// Creates a new [`PacketProcessor`] with the provided configuration.
    #[must_use]
    pub fn new(config: ServiceConfig) -> Self {
        Self {
            config: Some(config),
            stats: HashMap::new(),
        }
    }

    /// Processes an incoming raw packet payload safely.
    ///
    /// # Errors
    /// Returns [`ProcessorError`] if the payload header is missing, malformed, or if the
    /// processor has no active configuration.
    pub fn process_packet(
        &mut self,
        source_ip: &str,
        raw_payload: &str,
    ) -> Result<String, ProcessorError> {
        let config = self
            .config
            .as_ref()
            .ok_or_else(|| ProcessorError::InvalidEndpoint("unconfigured processor".into()))?;

        // 1. Validate IP against allowed list
        if !config.allowed_ips.is_empty()
            && !config
                .allowed_ips
                .iter()
                .any(|allowed| allowed == source_ip)
        {
            return Err(ProcessorError::IpNotAllowed(source_ip.to_string()));
        }

        // 2. Safe parse header without unwrap
        let header_str = raw_payload
            .split(':')
            .next()
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ProcessorError::MalformedHeader(raw_payload.to_string()))?;

        let header_val: u32 = header_str
            .parse()
            .map_err(|_| ProcessorError::InvalidHeaderNumber(header_str.to_string()))?;

        // 3. Zero redundant clones: use entry API to allocate only on first insert
        self.stats
            .entry(source_ip.to_string())
            .and_modify(|count| *count += 1)
            .or_insert(1);

        // 4. Extract host safely
        let host = config
            .endpoint
            .split("://")
            .nth(1)
            .ok_or_else(|| ProcessorError::InvalidEndpoint(config.endpoint.clone()))?;

        Ok(format!("{host}:{header_val}:{source_ip}"))
    }

    /// Returns packet count for a given source IP without string cloning.
    #[must_use]
    pub fn get_count(&self, source_ip: &str) -> u64 {
        self.stats.get(source_ip).copied().unwrap_or(0)
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_packet_flow() {
        let config = ServiceConfig::new(
            "tcp://edge-gateway.internal",
            5000,
            3,
            vec!["192.168.1.100".to_string()],
        )
        .expect("valid config must build");

        let mut processor = PacketProcessor::new(config);
        let result = processor.process_packet("192.168.1.100", "42:binary_data");

        assert_eq!(
            result,
            Ok("edge-gateway.internal:42:192.168.1.100".to_string())
        );
        assert_eq!(processor.get_count("192.168.1.100"), 1);

        // Process a second packet
        let _ = processor.process_packet("192.168.1.100", "43:binary_data_2");
        assert_eq!(processor.get_count("192.168.1.100"), 2);
    }

    #[test]
    fn test_error_handling_invalid_endpoint() {
        let config_res = ServiceConfig::new("invalid_no_scheme", 1000, 1, vec![]);
        assert!(matches!(
            config_res,
            Err(ProcessorError::InvalidEndpoint(_))
        ));
    }

    #[test]
    fn test_error_handling_malformed_header() {
        let config = ServiceConfig::new("tcp://localhost", 1000, 1, vec![]).expect("valid config");
        let mut processor = PacketProcessor::new(config);

        let err = processor.process_packet("10.0.0.1", "not_a_number:payload");
        assert!(matches!(err, Err(ProcessorError::InvalidHeaderNumber(_))));
    }

    #[test]
    fn test_error_handling_disallowed_ip() {
        let config = ServiceConfig::new("tcp://localhost", 1000, 1, vec!["127.0.0.1".to_string()])
            .expect("valid config");
        let mut processor = PacketProcessor::new(config);

        let err = processor.process_packet("10.0.0.99", "100:payload");
        assert_eq!(
            err,
            Err(ProcessorError::IpNotAllowed("10.0.0.99".to_string()))
        );
    }
}
