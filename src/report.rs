use std::fmt;

pub trait Position {
    fn get_pos(&self) -> usize;
}

pub trait Report: Position + fmt::Display {
    // Take an error and the source code.
    // Then, report:
    // - Error
    // - Line number and column
    fn report(&self, source: &str) -> String {
        let pos = self.get_pos();

        let mut lines = source.lines().enumerate();

        let mut visited_len = 0;

        loop {
            let Some((line_idx, line)) = lines.next() else {
                // E.g., UnexpectedEOF.
                return format!("error: {}\nat end of file", self);
            };

            // var abc = 0; -> Assume token is ";" (byte 11 -> pos 11)
            // Length of this line in bytes: 12

            if pos < visited_len + line.len() {
                // This is the line of this token.
                // Assume there were lines above, for example:
                // var xyz = 0; -> visited_len = 12
                // var abc = 1; -> this is the line, and token is var -> pos 12 (visited_len = 24)
                // column? -> 0 = pos - visited_len
                // If we get a negative column, that can only be because we are in the first line.
                let line_nr = line_idx + 1;
                let column_nr = pos - visited_len + 1;

                return format!("error: {}\nat line {}, column {}", self, line_nr, column_nr);
            }

            visited_len = visited_len + line.len();
        }
    }
}
