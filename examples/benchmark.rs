use rust_field_test::naive_service;
use rust_field_test::pro_service;
use std::time::Instant;

fn main() {
    println!("=== RUST FIELD TEST: BENCHMARK & METRIC COMPARISON ===\n");

    const ITERATIONS: usize = 100_000;
    let ip = "192.168.1.50".to_string();
    let payload = "42:sensor_telemetry_payload_data_stream".to_string();

    // 1. Benchmark Naive Service (Without Fielding Pro Rules)
    let naive_cfg = naive_service::ServiceConfig {
        endpoint: "https://telemetry.edge.internal".to_string(),
        timeout_ms: 1000,
        retries: 3,
        allowed_ips: vec![ip.clone()],
    };
    let mut naive_processor = naive_service::PacketProcessor::new(&naive_cfg);

    let start_naive = Instant::now();
    for _ in 0..ITERATIONS {
        let _ = naive_processor.process_packet(&ip, &payload);
    }
    let dur_naive = start_naive.elapsed();

    // 2. Benchmark Pro Service (Fielded with rust-accuracy)
    let pro_cfg = pro_service::ServiceConfig::new(
        "https://telemetry.edge.internal",
        1000,
        3,
        vec![ip.clone()],
    )
    .expect("valid config");
    let mut pro_processor = pro_service::PacketProcessor::new(pro_cfg);

    let start_pro = Instant::now();
    for _ in 0..ITERATIONS {
        let _ = pro_processor.process_packet(&ip, &payload);
    }
    let dur_pro = start_pro.elapsed();

    println!("Iterations: {}", ITERATIONS);
    println!("Without Fielding (Naive / Standard LLM):  {:?} ({:.2} ns/op)", dur_naive, (dur_naive.as_nanos() as f64) / (ITERATIONS as f64));
    println!("With Fielding (rust-accuracy Pro Rules):  {:?} ({:.2} ns/op)", dur_pro, (dur_pro.as_nanos() as f64) / (ITERATIONS as f64));
    
    let speedup = (dur_naive.as_secs_f64() / dur_pro.as_secs_f64());
    println!("Speedup / Efficiency Gain: {:.2}x faster", speedup);
}
