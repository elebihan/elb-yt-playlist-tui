## [0.2.0] - 2026-12-31

### 🚀 Features

- Implement Watch Later search TUI
- Add thumbnail preview
- Add video info beside thumbnail preview
- Add duration sorting
- Add live yt-dlp playlist provider
- Add playlist picker with Watch Later source
- Add history playlist source
- Add liked videos playlist source
- Cache loaded playlist sources in memory
- Cache playlist sources on disk
- Sync current playlist source

### ⚡ Performance

- Avoid idle redraws and list item allocations
- Render only visible list items
- Normalize search text in one pass

### 🧪 Testing

- Cover query and sort preservation on sync
