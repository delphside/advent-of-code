use aoc::Answer;

mod top;
use top::Top;

mod counter;
use counter::Counter;

pub fn part1(input: &str) -> Answer {
    let input = input.as_bytes();
    let id_length = {
        let mut i = 0;
        while input[i] != b'\n' {
            i += 1;
        }
        i
    };
    match id_length {
        2 => solve_part1::<2>(input),
        3 => solve_part1::<3>(input),
        _ => unreachable!(),
    }
}

pub fn part2(input: &str) -> Answer {
    let _ = input;
    Answer::unsolved()
}

aoc::tests!(part1, part2);

type Value = u16;
type Count = u16;

fn solve_part1<const N: usize>(input: &[u8]) -> Answer {
    let mut arr: [Count; 1000] = [0; 1000];

    let mut i = 0;
    while i < input.len() {
        let value = parse_bytes(&input[i..i + N]);
        arr[value as usize] += 1;
        i += N + 1;
    }

    let mut top = Top::<3, Counter<Value, Count>>::new();
    for (value, count) in arr.into_iter().enumerate() {
        let value = value as Value;
        top.add(Counter::new(value, count));
    }
    let k0 = top[0].item;
    let k1 = top[1].item;
    let k2 = top[2].item;
    let answer = k0 as u32 * k1 as u32 * k2 as u32;
    Answer::from(answer)
}

fn parse_bytes(bytes: &[u8]) -> Value {
    let mut result = 0;
    for b in bytes {
        result = 10 * result + (*b - b'0') as Value;
    }
    result
}
