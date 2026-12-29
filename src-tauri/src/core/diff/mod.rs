use serde::{Deserialize, Serialize};

const MAX_LCS_LINES: usize = 1_500;

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum DiffOp {
    Equal,
    Added,
    Removed,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct DiffLine {
    pub op: DiffOp,
    pub text: String,
    pub left_line: Option<usize>,
    pub right_line: Option<usize>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiffSummary {
    pub added: usize,
    pub removed: usize,
    pub unchanged: usize,
    pub truncated: bool,
    pub lines: Vec<DiffLine>,
}

/// İki metni satır bazlı karşılaştırır (büyük metinlerde bellek korumalı).
pub fn compare_texts(left: &str, right: &str) -> DiffSummary {
    let a: Vec<&str> = left.lines().collect();
    let b: Vec<&str> = right.lines().collect();

    if a.len() <= MAX_LCS_LINES && b.len() <= MAX_LCS_LINES {
        return lcs_diff(&a, &b);
    }

    let truncated = true;
    let a_slice = &a[..a.len().min(MAX_LCS_LINES)];
    let b_slice = &b[..b.len().min(MAX_LCS_LINES)];
    let mut summary = lcs_diff(a_slice, b_slice);
    summary.truncated = truncated;
    summary
}

fn lcs_diff(a: &[&str], b: &[&str]) -> DiffSummary {
    let n = a.len();
    let m = b.len();
    let width = m + 1;
    let mut dp = vec![0u32; (n + 1) * width];

    for i in (0..n).rev() {
        for j in (0..m).rev() {
            dp[i * width + j] = if a[i] == b[j] {
                dp[(i + 1) * width + (j + 1)] + 1
            } else {
                dp[(i + 1) * width + j].max(dp[i * width + (j + 1)])
            };
        }
    }

    let mut lines = Vec::with_capacity(n.max(m));
    let (mut i, mut j) = (0usize, 0usize);
    let (mut added, mut removed, mut unchanged) = (0usize, 0usize, 0usize);

    while i < n && j < m {
        if a[i] == b[j] {
            lines.push(DiffLine {
                op: DiffOp::Equal,
                text: a[i].to_string(),
                left_line: Some(i + 1),
                right_line: Some(j + 1),
            });
            unchanged += 1;
            i += 1;
            j += 1;
        } else if dp[(i + 1) * width + j] >= dp[i * width + (j + 1)] {
            lines.push(DiffLine {
                op: DiffOp::Removed,
                text: a[i].to_string(),
                left_line: Some(i + 1),
                right_line: None,
            });
            removed += 1;
            i += 1;
        } else {
            lines.push(DiffLine {
                op: DiffOp::Added,
                text: b[j].to_string(),
                left_line: None,
                right_line: Some(j + 1),
            });
            added += 1;
            j += 1;
        }
    }

    while i < n {
        lines.push(DiffLine {
            op: DiffOp::Removed,
            text: a[i].to_string(),
            left_line: Some(i + 1),
            right_line: None,
        });
        removed += 1;
        i += 1;
    }

    while j < m {
        lines.push(DiffLine {
            op: DiffOp::Added,
            text: b[j].to_string(),
            left_line: None,
            right_line: Some(j + 1),
        });
        added += 1;
        j += 1;
    }

    DiffSummary {
        added,
        removed,
        unchanged,
        truncated: false,
        lines,
    }
}
