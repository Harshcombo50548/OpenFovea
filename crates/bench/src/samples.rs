use std::fmt;
use std::io::{self, BufRead};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PixelPosition {
    pub x_px: f64,
    pub y_px: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GazeSample {
    pub(crate) time_ms: f64,
    pub(crate) gaze: Option<PixelPosition>,
}

impl GazeSample {
    pub fn time_ms(&self) -> f64 {
        self.time_ms
    }
}

#[derive(Debug)]
pub struct RefusedLine {
    pub number: usize,
    pub problem: LineProblem,
}

#[derive(Debug)]
pub enum LineProblem {
    Unreadable(io::Error),
    WrongFormat(String),
    NotFinite(String),
    HalfAPosition,
    TimeRunsBackwards { previous_ms: f64, time_ms: f64 },
}

impl fmt::Display for RefusedLine {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: ", self.number)?;
        match &self.problem {
            LineProblem::Unreadable(error) => write!(f, "{error}"),
            LineProblem::WrongFormat(line) => {
                write!(f, "expected time_ms,x_px,y_px but got {line:?}")
            }
            LineProblem::NotFinite(field) => write!(f, "{field:?} is not a finite number"),
            LineProblem::HalfAPosition => f.write_str("only one of x_px and y_px is given"),
            LineProblem::TimeRunsBackwards {
                previous_ms,
                time_ms,
            } => write!(f, "time runs backwards from {previous_ms} to {time_ms} ms"),
        }
    }
}

impl std::error::Error for RefusedLine {}

pub fn read_samples(input: impl BufRead) -> impl Iterator<Item = Result<GazeSample, RefusedLine>> {
    let mut previous_ms = f64::NEG_INFINITY;
    (1..).zip(input.lines()).map(move |(number, line)| {
        let sample = line
            .map_err(LineProblem::Unreadable)
            .and_then(|line| parse_sample(&line))
            .and_then(|sample| {
                if sample.time_ms < previous_ms {
                    Err(LineProblem::TimeRunsBackwards {
                        previous_ms,
                        time_ms: sample.time_ms,
                    })
                } else {
                    Ok(sample)
                }
            })
            .map_err(|problem| RefusedLine { number, problem })?;
        previous_ms = sample.time_ms;
        Ok(sample)
    })
}

fn parse_sample(line: &str) -> Result<GazeSample, LineProblem> {
    let fields: Vec<&str> = line.split(',').collect();
    let &[time_ms, x_px, y_px] = fields.as_slice() else {
        return Err(LineProblem::WrongFormat(line.to_owned()));
    };
    let gaze = match (x_px, y_px) {
        ("", "") => None,
        ("", _) | (_, "") => return Err(LineProblem::HalfAPosition),
        _ => Some(PixelPosition {
            x_px: finite(x_px)?,
            y_px: finite(y_px)?,
        }),
    };
    Ok(GazeSample {
        time_ms: finite(time_ms)?,
        gaze,
    })
}

fn finite(field: &str) -> Result<f64, LineProblem> {
    match field.parse::<f64>() {
        Ok(number) if number.is_finite() => Ok(number),
        _ => Err(LineProblem::NotFinite(field.to_owned())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(input: &[u8]) -> Result<Vec<GazeSample>, RefusedLine> {
        read_samples(input).collect()
    }

    #[test]
    fn reads_positions_and_lost_samples_with_either_line_ending() {
        let samples = read("1234.5,,\r\n1250.25,-12.5,1440\n1250.25,0,0".as_bytes());
        let seen = |x_px, y_px| Some(PixelPosition { x_px, y_px });
        let expected = [
            (1234.5, None),
            (1250.25, seen(-12.5, 1440.0)),
            (1250.25, seen(0.0, 0.0)),
        ]
        .map(|(time_ms, gaze)| GazeSample { time_ms, gaze });
        assert_eq!(samples.unwrap(), expected);
    }

    #[test]
    fn names_the_line_that_cannot_be_read_and_the_reason() {
        for (bad_line, reason) in [
            ("", "expected time_ms,x_px,y_px but got \"\""),
            ("30", "expected time_ms,x_px,y_px but got \"30\""),
            ("30,5", "expected time_ms,x_px,y_px but got \"30,5\""),
            (
                "30,5,5,1",
                "expected time_ms,x_px,y_px but got \"30,5,5,1\"",
            ),
            ("30,x,5", "\"x\" is not a finite number"),
            ("30,5, 5", "\" 5\" is not a finite number"),
            (",5,5", "\"\" is not a finite number"),
            (",,", "\"\" is not a finite number"),
            ("NaN,5,5", "\"NaN\" is not a finite number"),
            ("inf,,", "\"inf\" is not a finite number"),
            ("30,nan,5", "\"nan\" is not a finite number"),
            ("30,5,-inf", "\"-inf\" is not a finite number"),
            ("30,1e999,5", "\"1e999\" is not a finite number"),
            ("30,5,", "only one of x_px and y_px is given"),
            ("30,,5", "only one of x_px and y_px is given"),
            ("19.5,5,5", "time runs backwards from 20 to 19.5 ms"),
            ("19.5,,", "time runs backwards from 20 to 19.5 ms"),
        ] {
            let input = format!("10,5,5\n20,,\n{bad_line}\n40,5,5\n");
            let refused = read(input.as_bytes()).unwrap_err();
            assert_eq!(refused.to_string(), format!("line 3: {reason}"));
        }
    }

    #[test]
    fn names_the_line_that_is_not_text() {
        let refused = read(b"10,5,5\n20,\xff,5\n").unwrap_err();
        assert_eq!(refused.number, 2);
        assert!(matches!(refused.problem, LineProblem::Unreadable(_)));
    }
}
