//! Internal arena costs, independent of windowing and GPU submission.

use bench_metrics::{BenchMeasurement, CountingAllocator, MetricReport, allocation_stats};
use criterion::{BenchmarkId, Criterion, criterion_group, criterion_main};
use gpui::private::Arena;
use std::{alloc::System, hint::black_box, time::Duration};

#[global_allocator]
static ALLOCATOR: CountingAllocator = CountingAllocator::new(System);

fn events(arena: &mut Arena, count: usize) -> usize {
    let mut checksum = 0;
    for index in 0..count {
        let event = arena.alloc(|| black_box(index));
        checksum += black_box(*event);
    }
    arena.clear();
    checksum
}

fn nested_elements(arena: &mut Arena, count: usize) -> usize {
    let mut checksum = 0;
    for index in 0..count {
        let child = arena.alloc(|| black_box(index));
        let parent = arena.alloc(|| child);
        checksum += black_box(**parent);
    }
    arena.clear();
    checksum
}

fn arena_batches(criterion: &mut Criterion<BenchMeasurement>) {
    let mut group = criterion.benchmark_group("Arena");
    for (name, run) in [
        ("events", events as fn(&mut Arena, usize) -> usize),
        ("nested_elements", nested_elements),
    ] {
        for count in [0_usize, 64, 1_024, 16_384] {
            let report = MetricReport::new();
            group.bench_with_input(BenchmarkId::new(name, count), &count, |bencher, &count| {
                let before = allocation_stats().expect("counting allocator is installed");
                let mut arena = Arena::new(1024 * 1024);
                let expected = count * count.saturating_sub(1) / 2;
                assert_eq!(run(&mut arena, count), expected);
                let retained = allocation_stats()
                    .expect("counting allocator is installed")
                    .live_bytes()
                    - before.live_bytes();
                eprintln!(
                    "  {name}/{count}: retained={retained} bytes, chunks={} bytes",
                    arena.capacity()
                );
                report.iter(bencher, || black_box(run(&mut arena, count)));
            });
            report.print("  ");
        }
    }
    group.finish();
}

criterion_group! {
    name = benches;
    config = Criterion::default()
        .with_measurement(BenchMeasurement::from_env_or_exit())
        .warm_up_time(Duration::from_millis(100))
        .measurement_time(Duration::from_millis(300))
        .sample_size(10);
    targets = arena_batches
}
criterion_main!(benches);
