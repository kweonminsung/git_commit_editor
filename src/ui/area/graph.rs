use ratatui::{Frame, layout::Rect, text::Line, widgets::{Block, Borders, Paragraph}};

pub fn render(frame: &mut Frame, area: Rect) {
    let block = Block::new()
        .borders(Borders::ALL);

    let commits: Vec<&str> = vec![
        "commit 1: Initial commit",
        "commit 2: Added README",
        "commit 3: Implemented feature X",
        "commit 4: Fixed bug Y",
        "commit 5: Improved performance",
        "commit 6: Updated documentation",
        "commit 7: Refactored codebase",
        "commit 8: Added tests",
        "commit 9: Release v1.0.0",
        "commit 10: Hotfix for issue Z",
        "commit 11: Code cleanup",
        "commit 12: Updated dependencies",
        "commit 13: Improved UI",
        "commit 14: Optimized algorithms",
        "commit 15: Final review before launch",
        "commit 16: Post-launch fixes",
        "commit 17: Added new feature Y",
        "commit 18: Security patches",
        "commit 19: Performance tuning",
        "commit 20: End of commit history",
        "commit 21: Minor tweaks",
        "commit 22: Updated configuration",
        "commit 23: Improved logging",
        "commit 24: Added analytics",
        "commit 25: Final adjustments",
        "commit 26: Documentation overhaul",
        "commit 27: Code optimization",
        "commit 28: Bug fixes and improvements",
        "commit 29: New feature Z",
        "commit 30: Project wrap-up",
        "commit 31: Last minute changes",
        "commit 32: Final commit",
    ];

    let paragraph = Paragraph::new(commits.iter().map(|&c| Line::from(c)).collect::<Vec<Line>>())
        .block(block)
        .scroll((0, 0));

    frame.render_widget(
        paragraph,
            area,
        )
}