package com.laptopcontrol.app.ui.model

object MockData {
    val sampleLaptop = LaptopStatus(
        name = "StudioBook-16",
        model = "Windows 11 Pro 24H2",
        isOnline = true,
        connectionType = ConnectionType.Local,
        lastSeenLabel = "Just now",
        osVersion = "Windows 11 Pro · 24H2",
        uptimeLabel = "2d 14h 22m",
        localAddress = "192.168.1.42:8443",
        tailscaleAddress = "https://laptopcontrol-relay.workers.dev",
        cpuPercent = 34f,
        ramPercent = 62f,
        ramUsedGb = 19.8f,
        ramTotalGb = 32f,
        batteryPercent = 82,
        isCharging = true,
        temperatureCelsius = 58f,
    )

    val staleLaptop = sampleLaptop.copy(
        isOnline = false,
        lastSeenLabel = "14 minutes ago · 6:14 PM",
    )

    fun seriesFor(range: HistoryRange): MetricSeries = when (range) {
        HistoryRange.OneMin -> MetricSeries(
            cpu = listOf(28f, 30f, 35f, 42f, 39f, 31f, 29f, 34f, 45f, 40f, 36f, 32f, 34f),
            ram = listOf(60f, 60f, 61f, 61f, 62f, 62f, 62f, 61f, 62f, 62f, 63f, 62f, 62f),
            temperature = listOf(55f, 56f, 57f, 60f, 59f, 57f, 56f, 57f, 61f, 60f, 59f, 58f, 58f),
        )
        HistoryRange.FiveMin -> MetricSeries(
            cpu = listOf(22f, 25f, 38f, 52f, 48f, 34f, 29f, 41f, 63f, 54f, 42f, 37f, 31f, 34f, 36f),
            ram = listOf(54f, 55f, 56f, 58f, 59f, 60f, 59f, 60f, 62f, 63f, 62f, 62f, 61f, 62f, 62f),
            temperature = listOf(49f, 50f, 54f, 62f, 61f, 56f, 53f, 57f, 66f, 64f, 60f, 58f, 56f, 58f, 58f),
        )
        HistoryRange.FifteenMin -> MetricSeries(
            cpu = listOf(18f, 21f, 19f, 44f, 68f, 59f, 37f, 28f, 31f, 49f, 55f, 40f, 33f, 39f, 36f, 34f),
            ram = listOf(48f, 49f, 50f, 54f, 58f, 59f, 57f, 56f, 58f, 60f, 61f, 62f, 62f, 61f, 62f, 62f),
            temperature = listOf(44f, 46f, 45f, 56f, 69f, 66f, 57f, 52f, 53f, 61f, 63f, 59f, 56f, 59f, 58f, 58f),
        )
    }

    val samplePhotos = listOf(
        CapturedPhoto(
            id = "ph-001",
            timestampLabel = "Today, 6:12 PM",
            relativeTime = "16m ago",
            source = PhotoSource.WrongPassword,
            cameraStatusNote = "Event ID 4625 · Lock screen",
            sizeLabel = "412 KB",
            isSaved = false,
        ),
        CapturedPhoto(
            id = "ph-002",
            timestampLabel = "Today, 4:45 PM",
            relativeTime = "1h 43m ago",
            source = PhotoSource.Manual,
            cameraStatusNote = "On-demand capture · Desk",
            sizeLabel = "528 KB",
            isSaved = true,
        ),
        CapturedPhoto(
            id = "ph-003",
            timestampLabel = "Yesterday, 11:04 PM",
            relativeTime = "19h ago",
            source = PhotoSource.Manual,
            cameraStatusNote = "On-demand capture",
            sizeLabel = "486 KB",
            isSaved = false,
        ),
        CapturedPhoto(
            id = "ph-004",
            timestampLabel = "Dec 21, 9:18 AM",
            relativeTime = "2d ago",
            source = PhotoSource.WrongPassword,
            cameraStatusNote = "Event ID 4625 · Login attempt",
            sizeLabel = "394 KB",
            isSaved = false,
        ),
    )

    val sampleActivityLog = listOf(
        ActivityLogEntry(
            id = "log-1",
            title = "Wrong password photo captured",
            detail = "Windows Security Event ID 4625 · Notice shown on laptop",
            timestamp = "Today, 6:12 PM",
            isAlert = true,
        ),
        ActivityLogEntry(
            id = "log-2",
            title = "Timed shutdown scheduled",
            detail = "Shutdown in 30 minutes · Verified with fingerprint",
            timestamp = "Today, 6:06 PM",
        ),
        ActivityLogEntry(
            id = "log-3",
            title = "Manual photo captured",
            detail = "Encrypted & stored locally · 14-day retention",
            timestamp = "Today, 4:45 PM",
        ),
        ActivityLogEntry(
            id = "log-4",
            title = "Screen locked remotely",
            detail = "Via Local Wi-Fi (192.168.1.42)",
            timestamp = "Today, 2:19 PM",
        ),
        ActivityLogEntry(
            id = "log-5",
            title = "Connected over Tailscale",
            detail = "Auto-switched from Local Wi-Fi",
            timestamp = "Yesterday, 8:41 PM",
        ),
    )
}
