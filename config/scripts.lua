local function volume()
    local function display_device(widgets, offset, device, device_type)
        if device then
            table.insert(widgets, Widget.Text {
                text = device.Name,
                scrolling = true,
                repeats = Repeat.Once,
                position = { x = 0, y = offset },
                size = { width = math.floor(SCREEN.Width * 2 / 3), height = SCREEN.Height / 2 },
                animation_group = 1,
            })
            table.insert(widgets, Widget.Text {
                text = device.IsMuted and ' M ' or string.format("%3d", device.Volume),
                font_size = 24,
                text_offset = 1,
                position = { x = math.floor(SCREEN.Width * 2 / 3), y = offset },
                size = { width = math.floor(SCREEN.Width / 3), height = SCREEN.Height / 2 },
            })
        else
            table.insert(widgets, Widget.Text {
                text = string.format('No %s device', device_type),
                scrolling = true,
                repeats = Repeat.Once,
                position = { x = 0, y = offset },
                size = { width = SCREEN.Width, height = SCREEN.Height / 2 },
                animation_group = 1,
            })
        end
    end

    local widgets = {}
    display_device(widgets, 0, AUDIO.Output, 'output')
    display_device(widgets, SCREEN.Height / 2, AUDIO.Input, 'input')
    return {
        widgets = widgets,
        duration = Duration.from_secs(2),
    }
end

local function media(source)
    local function format_artist_title(title, artist, source)
        if artist and title then
            return artist .. ' - ' .. title
        end
        return artist or title or source
    end

    return {
        widgets = {
            Widget.Bar {
                value = source.Position,
                range = { min = 0, max = source.Duration or 0 },
                position = { x = 0, y = 0 },
                size = { width = SCREEN.Width, height = 2 },
            },
            Widget.Text {
                text = format_artist_title(source.Artist, source.Title, source.Source),
                scrolling = true,
                position = { x = 0, y = 2 },
                size = { width = SCREEN.Width, height = 20 },
            },
            Widget.Text {
                text = string.format("%02d:%02d", CLOCK.Hours, CLOCK.Minutes),
                position = { x = 0, y = SCREEN.Height - 18 },
                size = { width = 50, height = 18 },
            },
            Widget.Text {
                text = string.format("%.3s%02d", CLOCK.MonthNames[CLOCK.Month], CLOCK.MonthDay),
                position = { x = SCREEN.Width - 50, y = SCREEN.Height - 18 },
                size = { width = 50, height = 18 },
            },
            Widget.Bar {
                value = CLOCK.Seconds,
                range = { min = 0, max = 59 },
                position = { x = 0, y = SCREEN.Height - 2 },
                size = { width = SCREEN.Width, height = 2 },
            },
        },
        duration = Duration.from_secs(1),
    }
end

local function clock()
    return {
        widgets = {
            Widget.Text {
                text = string.format("%02d", CLOCK.Hours),
                font_size = 48,
                text_offset = 1,
                position = { x = 10, y = 0 },
                size = { width = SCREEN.Width / 2, height = SCREEN.Height - 3 },
            },
            Widget.Text {
                text = string.format("%02d", CLOCK.Minutes),
                font_size = 34,
                text_offset = 1,
                position = { x = SCREEN.Width / 2 + 3, y = 0 },
                size = { width = 54, height = 26 },
            },
            Widget.Text {
                text = string.format("%.3s%02d", CLOCK.MonthNames[CLOCK.Month], CLOCK.MonthDay),
                position = { x = SCREEN.Width / 2 + 6, y = 26 },
                size = { width = 54, height = 14 },
            },
            Widget.Bar {
                value = CLOCK.Seconds,
                range = { min = 0, max = 59 },
                position = { x = 0, y = SCREEN.Height - 2 },
                size = { width = SCREEN.Width, height = 2 },
            }
        },
        duration = Duration.from_secs(1),
    }
end

local function weather()
    local value
    local unit
    if CLOCK.Seconds % 10 < 5 then
        value = string.format("%3d", math.round(WEATHER.Temperature))
        unit = '°' .. WEATHER.TemperatureUnit
    else
        value = string.format("%3d", math.round(WEATHER.WindSpeed))
        unit = WEATHER.WindSpeedUnit
    end

    return {
        widgets = {
            Widget.Image {
                image = WEATHER[WEATHER.ImageKey],
                position = { x = 0, y = 0 },
                size = { width = SCREEN.Height, height = SCREEN.Height },
            },
            Widget.Text {
                text = value,
                font_size = 30,
                text_offset = 1,
                position = { x = SCREEN.Height, y = 0 },
                size = { width = SCREEN.Height * 2, height = math.floor(SCREEN.Height * 2 / 3) },
            },
            Widget.Text {
                text = unit,
                position = { x = 96, y = 0 },
                size = { width = 30, height = 13 },
            },
            Widget.Text {
                text = string.format("%.3s %02d:%02d", CLOCK.DayNames[CLOCK.WeekDay], CLOCK.Hours, CLOCK.Minutes),
                position = { x = SCREEN.Height + 4, y = SCREEN.Height / 2 + 4 },
                size = { width = SCREEN.Height * 2, height = SCREEN.Height / 2 - 4 },
            },
            Widget.Bar {
                value = CLOCK.Seconds,
                range = { min = 0, max = 59 },
                position = { x = 0, y = SCREEN.Height - 2 },
                size = { width = SCREEN.Width, height = 2 },
            },
        },
        duration = Duration.from_secs(1),
    }
end

local function system()
    local function bytes_to_gb(bytes)
        return bytes / 1024 / 1024 / 1024
    end

    local cpu = SYSTEM.Cpus[1]
    local gpu = SYSTEM.Gpus[1]
    local mem = SYSTEM.Memory
    local cpu_temperature = cpu.Temperature and math.round(cpu.Temperature) or '--'
    return {
        widgets = {
            Widget.Text {
                text = string.format('CPU: %.1f%% %s°%s', cpu.Utilization, cpu_temperature, SYSTEM.TemperatureUnit),
                font_size = 13,
                position = { x = 0, y = 0 },
                size = { width = SCREEN.Width, height = math.floor(SCREEN.Height / 3) },
            },
            Widget.Text {
                text = string.format('GPU: %.1f%% %d°%s', gpu.Utilization, math.round(gpu.Temperature), SYSTEM.TemperatureUnit),
                font_size = 13,
                position = { x = 0, y = math.floor(SCREEN.Height / 3) },
                size = { width = SCREEN.Width, height = math.floor(SCREEN.Height / 3) },
            },
            Widget.Text {
                text = string.format('MEM: %.1f/%.1fGB', bytes_to_gb(mem.Used), bytes_to_gb(mem.Total)),
                font_size = 13,
                position = { x = 0, y = math.floor(SCREEN.Height * 2 / 3) },
                size = { width = SCREEN.Width, height = math.floor(SCREEN.Height / 3) },
            },
        },
        duration = Duration.from_secs(1),
    }
end

-- Helper function to easily register layout for any media source
function make_media_layout(source)
    return {
        layout = function() return media(_ENV[source]) end,
        run_on = {
            string.format('%s.Artist', source),
            string.format('%s.Progress', source),
            string.format('%s.Title', source)
        },
    }
end

ScreenBuilder.new('Emulator')
    :with_layout_group({
        {
            layout = volume,
            run_on = { 'AUDIO.Input', 'AUDIO.Output' },
        },
        make_media_layout('SPOTIFY'),
        {
            layout = clock,
            run_on = { 'CLOCK.Seconds' },
        },
    })
    :with_layout_group({
        {
            layout = system,
            run_on = { 'SYSTEM' },
        },
    })
    :with_layout_group({
        {
            layout = weather,
            run_on = { 'CLOCK.Seconds' },
        }
    })
    :with_layout_group_toggle({ 'KEY(RAlt)', 'KEY(RControl)' })
    :register()
