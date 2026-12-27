//! A small language model that tells studying, neutral things and entertainment apart.
//! It looks at words, pairs of words and pieces of words, so it copes with new words and with the
//! endings of Ukrainian, Russian and German. It runs on this PC only.
//! Train it with: cargo test --release train_brain -- --ignored --nocapture

use std::collections::HashMap;

#[cfg(test)]
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Topic {
    Learn,
    Plain,
    Fun,
}

#[cfg(test)]
const TOPICS: [Topic; 3] = [Topic::Learn, Topic::Plain, Topic::Fun];
/// Every feature falls into one of these buckets.
const BUCKETS: usize = 1 << 16;
/// Four bytes of scale, then one weight per bucket and topic.
static MODEL: &[u8] = include_bytes!("../model/brain.bin");

/// How likely each topic is, adding up to 1.
#[derive(Clone, Copy, Debug)]
pub struct Guess {
    pub learn: f32,
    pub plain: f32,
    pub fun: f32,
}

impl Guess {
    #[cfg(test)]
    pub fn best(&self) -> Topic {
        if self.learn >= self.plain && self.learn >= self.fun {
            Topic::Learn
        } else if self.fun >= self.plain {
            Topic::Fun
        } else {
            Topic::Plain
        }
    }

    fn from_scores(s: [f32; 3]) -> Guess {
        let top = s.iter().copied().fold(f32::MIN, f32::max);
        let e = s.map(|v| (v - top).exp());
        let sum: f32 = e.iter().sum();
        Guess { learn: e[0] / sum, plain: e[1] / sum, fun: e[2] / sum }
    }

    /// Adds knowledge from elsewhere, as evidence for each topic.
    pub fn with(&self, evidence: [f32; 3]) -> Guess {
        let log = |p: f32| p.max(1e-6).ln();
        Guess::from_scores([log(self.learn) + evidence[0], log(self.plain) + evidence[1], log(self.fun) + evidence[2]])
    }
}

/// FNV-1a: simple, and the same everywhere.
fn hash(kind: u8, parts: &[&[char]]) -> usize {
    let mut h = 0x811c9dc5u32 ^ kind as u32;
    for part in parts {
        for &c in *part {
            h = (h ^ c as u32).wrapping_mul(0x01000193);
        }
        h = (h ^ 0x1f).wrapping_mul(0x01000193);
    }
    (h ^ (h >> 15)) as usize % BUCKETS
}

/// The buckets of a text and how much each counts. The length of the text does not matter.
fn features(text: &str) -> Vec<(usize, f32)> {
    let lower = text.to_lowercase();
    // Numbers say little, so 2026 and 4 look alike.
    let words: Vec<Vec<char>> = lower
        .split(|c: char| !c.is_alphanumeric() && c != '+' && c != '#')
        .filter(|w| !w.is_empty())
        .take(120)
        .map(|w| if w.chars().all(|c| c.is_ascii_digit()) { vec!['0'] } else { w.chars().take(24).collect() })
        .collect();
    let mut out: Vec<(usize, f32)> = Vec::new();
    for (i, word) in words.iter().enumerate() {
        out.push((hash(1, &[word]), 1.0));
        if let Some(next) = words.get(i + 1) {
            out.push((hash(2, &[word, next]), 0.7));
        }
        let framed: Vec<char> = std::iter::once('<').chain(word.iter().copied()).chain(['>']).collect();
        for size in 3..=5 {
            for piece in framed.windows(size) {
                out.push((hash(3, &[piece]), 0.35));
            }
        }
    }
    out.sort_by_key(|f| f.0);
    out.dedup_by(|b, a| a.0 == b.0 && { a.1 += b.1; true });
    let length = out.iter().map(|f| f.1 * f.1).sum::<f32>().sqrt().max(1e-6);
    out.iter_mut().for_each(|f| f.1 /= length);
    out
}

/// What you taught her on top of the trained model. Things that sound alike are judged alike.
#[derive(Default)]
pub struct Lessons {
    weights: HashMap<usize, [f32; 3]>,
}

impl Lessons {
    /// Changes just enough that this text is judged the way you said, with a little margin
    /// (a passive-aggressive step). A text with nothing in common stays as it was.
    pub fn teach(&mut self, text: &str, for_work: bool) {
        const MARGIN: f32 = 1.5;
        const LARGEST: f32 = 6.0;
        let found = features(text);
        let s = self.scores(&found);
        let (right, wrong) = if for_work { (0, s[1].max(s[2])) } else { (2, s[0].max(s[1])) };
        // The features have length 1, so this moves the difference by exactly `step`.
        let step = (wrong + MARGIN - s[right]).clamp(0.0, LARGEST);
        for (bucket, amount) in found {
            let w = self.weights.entry(bucket).or_default();
            for (t, w) in w.iter_mut().enumerate() {
                *w += amount * step * if t == right { 0.5 } else { -0.5 };
            }
        }
    }

    fn scores(&self, found: &[(usize, f32)]) -> [f32; 3] {
        let mut s = model_scores(found);
        for (bucket, amount) in found {
            if let Some(w) = self.weights.get(bucket) {
                (0..3).for_each(|t| s[t] += amount * w[t]);
            }
        }
        s
    }

    pub fn read(&self, text: &str) -> Guess {
        Guess::from_scores(self.scores(&features(text)))
    }
}

fn model_scores(found: &[(usize, f32)]) -> [f32; 3] {
    let scale = f32::from_le_bytes([MODEL[0], MODEL[1], MODEL[2], MODEL[3]]);
    let mut scores = [0.0; 3];
    for (bucket, amount) in found {
        for (t, score) in scores.iter_mut().enumerate() {
            *score += amount * scale * MODEL[4 + bucket * 3 + t] as i8 as f32;
        }
    }
    scores
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    struct Example {
        text: String,
        topic: usize,
        from: String,
        test: bool,
    }

    fn examples() -> Vec<Example> {
        let mut all = Vec::new();
        for file in ["videos", "apps", "pages"] {
            let Ok(text) = std::fs::read_to_string(format!("tools/brain/data/{file}.jsonl")) else { continue };
            for line in text.lines() {
                let v: serde_json::Value = serde_json::from_str(line).unwrap();
                let topic = ["learn", "plain", "fun"].iter().position(|l| v["label"] == *l).unwrap();
                all.push(Example { text: format!("{} {}", v["title"].as_str().unwrap(), v["channel"].as_str().unwrap()), topic, from: v["topic"].as_str().unwrap().into(), test: v["test"] == true });
            }
        }
        all
    }

    /// Softmax regression, trained one example at a time with AdaGrad.
    fn train(data: &[&Example], rounds: usize) -> Vec<f32> {
        let prepared: Vec<_> = data.iter().map(|e| (features(&e.text), e.topic)).collect();
        // Rare topics count as much as common ones.
        let mut count = [0.0f32; 3];
        data.iter().for_each(|e| count[e.topic] += 1.0);
        let share = count.map(|c| data.len() as f32 / (3.0 * c.max(1.0)));
        let (mut w, mut seen) = (vec![0.0f32; BUCKETS * 3], vec![1e-3f32; BUCKETS * 3]);
        let mut order: Vec<usize> = (0..prepared.len()).collect();
        let mut dice = 12345u32;
        for _ in 0..rounds {
            for i in (1..order.len()).rev() {
                dice = dice.wrapping_mul(1664525).wrapping_add(1013904223);
                order.swap(i, (dice >> 8) as usize % (i + 1));
            }
            for &i in &order {
                let (x, topic) = &prepared[i];
                let mut s = [0.0; 3];
                for &(b, a) in x {
                    (0..3).for_each(|t| s[t] += a * w[b * 3 + t]);
                }
                let g = Guess::from_scores(s);
                for (t, p) in [g.learn, g.plain, g.fun].into_iter().enumerate() {
                    let wrong = (p - if t == *topic { 1.0 } else { 0.0 }) * share[*topic];
                    for &(b, a) in x {
                        let k = b * 3 + t;
                        let slope = wrong * a + 2e-5 * w[k];
                        seen[k] += slope * slope;
                        w[k] -= 0.25 * slope / seen[k].sqrt();
                    }
                }
            }
        }
        w
    }

    fn score(w: &[f32], text: &str) -> Guess {
        let mut s = [0.0; 3];
        for (b, a) in features(text) {
            (0..3).for_each(|t| s[t] += a * w[b * 3 + t]);
        }
        Guess::from_scores(s)
    }

    /// Measures on topics the model has never seen, then trains on everything and saves.
    #[test]
    #[ignore = "trains the model"]
    fn train_brain() {
        let all = examples();
        let (test, known): (Vec<_>, Vec<_>) = all.iter().partition(|e| e.test);
        println!("{} examples to learn from, {} from unseen topics", known.len(), test.len());
        for rounds in [5, 15, 40] {
            let w = train(&known, rounds);
            let mut table = [[0; 3]; 3];
            let mut per_topic: BTreeMap<&str, (usize, usize)> = BTreeMap::new();
            for e in &test {
                let best = TOPICS.iter().position(|t| *t == score(&w, &e.text).best()).unwrap();
                table[e.topic][best] += 1;
                let entry = per_topic.entry(&e.from).or_default();
                entry.0 += (best == e.topic) as usize;
                entry.1 += 1;
            }
            let right: usize = (0..3).map(|t| table[t][t]).sum();
            println!("{rounds} rounds: {:.1}% right; rows learn/plain/fun {table:?}", 100.0 * right as f32 / test.len().max(1) as f32);
            if rounds == 15 {
                per_topic.iter().for_each(|(t, (r, n))| println!("   {r:2}/{n:2} {t}"));
            }
        }
        // FAIR=1 leaves the unseen topics out of the saved model too, to measure the whole chain.
        let fair = std::env::var_os("FAIR").is_some();
        let w = train(&all.iter().filter(|e| !fair || !e.test).collect::<Vec<_>>(), 15);
        let scale = w.iter().fold(0.0f32, |m, v| m.max(v.abs())) / 127.0;
        let mut out = scale.to_le_bytes().to_vec();
        out.extend(w.iter().map(|v| (v / scale).round() as i8 as u8));
        std::fs::write("model/brain.bin", out).unwrap();
    }

    #[test]
    fn lessons_reach_similar_things_only() {
        let plain = Lessons::default();
        let mut taught = Lessons::default();
        let lesson = "Sicilian Defense best opening traps ChessDojo";
        assert!(plain.read(lesson).learn < 0.5);
        taught.teach(lesson, true);
        println!("before {:?}\nafter {:?}", plain.read(lesson), taught.read(lesson));
        assert!(taught.read(lesson).learn > 0.6);
        let alike = "Caro-Kann Defense best opening traps ChessDojo";
        println!("alike before {:?}\nafter {:?}", plain.read(alike), taught.read(alike));
        assert!(taught.read(alike).learn > plain.read(alike).learn + 0.15);
        for other in ["Funny cats compilation", "Рецепт борщу", "Linux networking tutorial", "Netflix watch series"] {
            assert!((taught.read(other).learn - plain.read(other).learn).abs() < 0.1, "{other}");
        }
        // The other way round, and changing your mind
        taught.teach(lesson, false);
        assert!(taught.read(lesson).fun > 0.6);
        // Teaching what she already knows changes nothing.
        let mut same = Lessons::default();
        same.teach("Python tutorial for beginners programming course", true);
        assert!(same.weights.values().flatten().all(|w| *w == 0.0));
        taught.teach("", true);
        assert!(taught.read("").learn.is_finite());
    }

    /// How often would harmless pages be closed, at different levels of certainty?
    #[test]
    #[ignore = "measures the trained model"]
    fn measure_pages() {
        let text = std::fs::read_to_string("tools/brain/data/pages.jsonl").unwrap();
        let rows: Vec<serde_json::Value> = text.lines().map(|l| serde_json::from_str(l).unwrap()).filter(|v: &serde_json::Value| v["test"] == true).collect();
        for sure in [0.6, 0.7, 0.8, 0.9] {
            let mut groups: BTreeMap<String, (u32, u32)> = BTreeMap::new();
            for v in &rows {
                let closed = Lessons::default().read(v["title"].as_str().unwrap()).fun >= sure;
                let g = groups.entry(format!("{} {}", v["label"].as_str().unwrap(), v["topic"].as_str().unwrap())).or_default();
                *g = (g.0 + closed as u32, g.1 + 1);
                if closed && v["label"] != "fun" && sure == 0.8 {
                    println!("   would close: {}", v["title"]);
                }
            }
            println!("sure {sure}: closed {groups:?}");
        }
    }

    #[test]
    fn features_ignore_case_and_length() {
        assert_eq!(features("Linux Course"), features("linux, COURSE!"));
        let size = |t: &str| features(t).iter().map(|f| f.1 * f.1).sum::<f32>();
        assert!((size("one") - 1.0).abs() < 1e-4 && (size(&"long text ".repeat(50)) - 1.0).abs() < 1e-4);
        assert!(features("").is_empty() && features("!!! 🎉").is_empty());
    }
}
