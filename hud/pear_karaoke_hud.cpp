#define NOMINMAX
#include <windows.h>
#include <atomic>
#include <algorithm>
#include <array>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <cstdio>
#include <string>
#include <utility>
#include <vector>
#include <winhttp.h>
#include "../third_party/vise.h"
#pragma comment(lib, "winhttp.lib")

namespace {
const vise_host_api_v1* host = nullptr;
vise_handle_t tick_handle{}, hud_handle{}, event_enabled_handle{};
HMODULE engine = nullptr;
using Start = uint32_t (WINAPI*)();
using Stop = void (WINAPI*)();
using CopyLine = size_t (WINAPI*)(unsigned char*, size_t);
struct LineTiming { uint64_t start_ms, end_ms, position_ms, sample_tick_ms; };
struct WordTiming { uint64_t start_ms, end_ms, start_byte, end_byte; };
struct VisualWord { size_t row; float start_width, end_width; std::string text; };
using CopyState = size_t (WINAPI*)(unsigned char*, size_t, LineTiming*);
using CopyStateV2 = size_t (WINAPI*)(unsigned char*, size_t, LineTiming*, WordTiming*, size_t, size_t*);
Stop stop = nullptr;
CopyLine copy_line = nullptr;
CopyState copy_state = nullptr;
CopyStateV2 copy_state_v2 = nullptr;
SRWLOCK line_lock = SRWLOCK_INIT;
char shown[2048]{};
LineTiming shown_timing{};
std::array<WordTiming, 128> shown_words{};
size_t shown_word_count = 0;
ULONGLONG shown_sample_ms = 0;
ULONGLONG shown_changed_ms = 0;
std::atomic<bool> active{false};
std::atomic<bool> karaoke_enabled{true};
std::atomic<bool> game_paused{false};
std::atomic<bool> cutscene_playing{false};
std::atomic<bool> vise_menu_open{false};
std::atomic<ULONGLONG> last_tick_ms{0};
std::atomic<unsigned> newer_version{0};
HANDLE update_worker = nullptr;
constexpr unsigned installed_version = 100; // v0.1.0; raise with each release
double elapsed = 0;
bool wheel_reported = false;
ULONGLONG wheel_reported_at = 0;

// One short background check at startup. A missing/unpublished release simply
// leaves the update notice hidden; the HUD and lyric worker never wait on it.
DWORD WINAPI check_release(void*) {
    HINTERNET session = WinHttpOpen(L"PearKaraoke/0.1.0", WINHTTP_ACCESS_TYPE_DEFAULT_PROXY,
        WINHTTP_NO_PROXY_NAME, WINHTTP_NO_PROXY_BYPASS, 0);
    if (!session) return 0;
    WinHttpSetTimeouts(session, 3000, 3000, 3000, 3000);
    HINTERNET connection = WinHttpConnect(session, L"api.github.com", INTERNET_DEFAULT_HTTPS_PORT, 0);
    HINTERNET request = connection ? WinHttpOpenRequest(connection, L"GET",
        L"/repos/weskerhelper/pear-karaoke/releases/latest", nullptr,
        WINHTTP_NO_REFERER, WINHTTP_DEFAULT_ACCEPT_TYPES, WINHTTP_FLAG_SECURE) : nullptr;
    if (request) {
        const wchar_t* headers = L"Accept: application/vnd.github+json\r\nX-GitHub-Api-Version: 2022-11-28";
        if (WinHttpSendRequest(request, headers, -1, nullptr, 0, 0, 0) && WinHttpReceiveResponse(request, nullptr)) {
            DWORD status = 0, size = sizeof(status);
            if (WinHttpQueryHeaders(request, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
                    WINHTTP_HEADER_NAME_BY_INDEX, &status, &size, WINHTTP_NO_HEADER_INDEX) && status == 200) {
                std::string body;
                char chunk[2048];
                DWORD got = 0;
                while (body.size() < 65536 && WinHttpReadData(request, chunk, sizeof(chunk), &got) && got)
                    body.append(chunk, got);
                const auto key = body.find("\"tag_name\"");
                if (key != std::string::npos) {
                    const auto colon = body.find(':', key);
                    const auto quote = colon == std::string::npos ? std::string::npos : body.find('"', colon + 1);
                    if (quote != std::string::npos) {
                        unsigned major = 0, minor = 0, patch = 0;
                        char tail = 0;
                        if (std::sscanf(body.c_str() + quote + 1, "v%u.%u.%u%c", &major, &minor, &patch, &tail) == 4 &&
                            tail == '"' && major < 100 && minor < 100 && patch < 100) {
                            const unsigned found = major * 10000 + minor * 100 + patch;
                            if (found > installed_version) newer_version.store(found, std::memory_order_release);
                        }
                    }
                }
            }
        }
        WinHttpCloseHandle(request);
    }
    if (connection) WinHttpCloseHandle(connection);
    WinHttpCloseHandle(session);
    return 0;
}

// VISE's optional pixel-text bridge is also used by the Pear phone panel.
struct UiBridge {
    uint32_t size; void* ctx;
    void* earlier[20];
    uint32_t (VISE_CALL* create_canvas)(void*, uint32_t, uint32_t);
    int (VISE_CALL* update_canvas)(void*, uint32_t, const uint8_t*, size_t, uint32_t);
    int (VISE_CALL* draw_canvas)(void*, uint32_t, float, float, float, float, float, float, float, float);
    void (VISE_CALL* destroy_canvas)(void*, uint32_t);
    void* later[6];
    void (VISE_CALL* draw_text_px)(void*, float, float, const char*, float, int32_t,
                                  float, float, float, float, int32_t);
};
UiBridge ui{};
bool ui_checked = false;
void bind_ui() {
    if (ui_checked) return;
    ui_checked = true;
    HMODULE core = GetModuleHandleW(L"vise_core.dll");
    if (!core) return;
    using GetBridge = int (VISE_CALL*)(void*, uint32_t);
    const auto get_bridge = reinterpret_cast<GetBridge>(GetProcAddress(core, "vise_core_get_ui_bridge"));
    if (!get_bridge || !get_bridge(&ui, sizeof(ui)) ||
        ui.size < offsetof(UiBridge, draw_text_px) + sizeof(ui.draw_text_px) || !ui.draw_text_px) ui = {};
}

vise_str_view_t view(const char* s) { return {s, std::strlen(s)}; }

void VISE_CALL on_control_event(void*, vise_str_view_t name, vise_str_view_t payload_json) {
    const bool value = payload_json.len == 4 &&
        std::memcmp(payload_json.data, "true", 4) == 0;
    const std::string event_name(name.data, name.len);
    if (event_name == "pear_karaoke:enabled")
        karaoke_enabled.store(value, std::memory_order_release);
}

template<class T> bool read_at(uintptr_t address, T& out) {
    SIZE_T read = 0;
    return address && ReadProcessMemory(GetCurrentProcess(), reinterpret_cast<const void*>(address),
        &out, sizeof(out), &read) && read == sizeof(out);
}

uintptr_t game_image_base() {
    if (!host || !host->target_image) return 0;
    vise_target_image_info_v1 image{};
    image.size = sizeof(image);
    if (host->target_image(host->ctx, &image) != VISE_OK ||
        image.image_size < 0xab5cdf8 + 8) return 0;
    return static_cast<uintptr_t>(image.base_address);
}

// Match Pear Radio's player_station check: a vehicle radio flag can turn on
// before its emitter actually starts playing. Off foot, the same current
// station field represents the player's headphones.
// Returning false is safe when the game build or any pointer does not match.
bool car_on_pear(uintptr_t base) {
    if (!base) return false;
    uintptr_t radio = 0, vtable = 0, vehicle = 0, station = 0, asset = 0;
    uint8_t on = 0;
    uint32_t station_hash = 0;
    if (!read_at(base + 0xab5cdf8, radio) || !radio ||
        !read_at(radio, vtable) || vtable != base + 0x61da110 ||
        !read_at(radio + 0x1000, on) || on != 1 ||
        !read_at(radio + 0xf90, vehicle)) return false;
    if (vehicle) {
        // This is the read-only vehicle emitter lookup Pear Radio uses.
        using EmitterForVehicle = uintptr_t (WINAPI*)(uintptr_t, uint32_t, uint32_t);
        const auto emitter_for_vehicle = reinterpret_cast<EmitterForVehicle>(base + 0x643e10);
        const uintptr_t emitter = emitter_for_vehicle(vehicle, 1, 0);
        uint32_t state = 0;
        if (!emitter || !read_at(emitter + 0x38c, state) || state != 2 ||
            !read_at(emitter + 0x1c0, station)) return false;
    } else if (!read_at(radio + 0xf60, station)) return false;
    return station && read_at(station + 0x360, asset) && asset &&
        read_at(asset + 8, station_hash) && station_hash == 0xF60CF1EA;
}

// RadioVolume identifies this byte as the game's radio-wheel visibility gate.
// It stays closed when D-pad Left is held but the wheel is unavailable.
bool game_radio_wheel_open(uintptr_t base) {
    if (!base) return false;
    uint8_t gate = 0;
    return read_at(base + 0x9E2FF10, gate) && gate == 1;
}

void VISE_CALL on_tick(void*, double dt) {
    last_tick_ms.store(GetTickCount64(), std::memory_order_release);
    elapsed += dt;
    if (elapsed < 0.1) return;
    elapsed = 0;
    int32_t menu_open = 0;
    if (host && host->is_menu_open &&
        host->is_menu_open(host->ctx, &menu_open) == VISE_OK)
        vise_menu_open.store(menu_open != 0, std::memory_order_release);
    // The game also exposes a read-only pause state. Natives are only called
    // from the script tick; the render callback uses the cached result.
    if (host && host->invoke_native) {
        vise_native_ctx_v1 call{};
        call.size = sizeof(call);
        if (host->invoke_native(host->ctx, 0x720E1FEEB8C2F549ULL, &call) == VISE_OK &&
            call.return_count > 0)
            game_paused.store(call.returns[0] != 0, std::memory_order_release);

        // Hide lyrics during story cutscenes even when the vehicle radio
        // continues playing. This native is verified in VISE's build map.
        vise_native_ctx_v1 scene{};
        scene.size = sizeof(scene);
        const bool in_scene = host->invoke_native(host->ctx, 0x5729033625EDA6F2ULL, &scene) == VISE_OK &&
            scene.return_count > 0 && scene.returns[0] != 0;
        cutscene_playing.store(in_scene, std::memory_order_release);
    }
    const uintptr_t base = game_image_base();
    const bool wheel_open = game_radio_wheel_open(base);
    const ULONGLONG now = GetTickCount64();
    if (host && host->emit_event &&
        (wheel_open != wheel_reported || (wheel_open && now - wheel_reported_at >= 500))) {
        char event[80];
        std::snprintf(event, sizeof(event), "{\"open\":%s,\"update\":%u}",
            wheel_open ? "true" : "false", newer_version.load(std::memory_order_acquire));
        host->emit_event(host->ctx, view("pear_karaoke:wheel"), view(event), VISE_EVENT_EMIT_NONE);
        wheel_reported = wheel_open;
        wheel_reported_at = now;
    }
    const bool enabled = car_on_pear(base);
    active.store(enabled, std::memory_order_release);
    char next[sizeof(shown)]{};
    LineTiming next_timing{};
    WordTiming next_words[128]{};
    size_t next_word_count = 0;
    if (enabled && copy_state_v2) copy_state_v2(reinterpret_cast<unsigned char*>(next), sizeof(next),
        &next_timing, next_words, 128, &next_word_count);
    else if (enabled && copy_state) copy_state(reinterpret_cast<unsigned char*>(next), sizeof(next), &next_timing);
    else if (enabled && copy_line) copy_line(reinterpret_cast<unsigned char*>(next), sizeof(next));
    AcquireSRWLockExclusive(&line_lock);
    if (std::strcmp(shown, next) != 0 ||
        (next[0] && next_timing.start_ms != shown_timing.start_ms)) {
        std::memcpy(shown, next, sizeof(shown));
        shown_changed_ms = GetTickCount64();
    }
    shown_timing = next_timing;
    shown_word_count = std::min<size_t>(next_word_count, shown_words.size());
    if (shown_word_count) std::memcpy(shown_words.data(), next_words,
        shown_word_count * sizeof(WordTiming));
    shown_sample_ms = GetTickCount64();
    ReleaseSRWLockExclusive(&line_lock);
}

float width(const vise_draw_api_v1* d, const std::string& line, float scale, float px) {
    float w = 0, h = 0;
    if (d->size >= offsetof(vise_draw_api_v1, measure_text_px) + sizeof(d->measure_text_px) &&
        d->measure_text_px) {
        d->measure_text_px(d->ctx, view(line.c_str()), px, 2, &w, &h);
    } else d->measure_text(d->ctx, view(line.c_str()), scale, &w, &h);
    return w;
}

std::vector<std::string> wrap(const vise_draw_api_v1* d, const std::string& value, float scale, float px) {
    const float max_width = std::min(d->viewport_width * .78f, 820.f * d->viewport_height / 1080.f);
    if (width(d, value, scale, px) <= max_width) return {value};
    std::vector<std::string> result;
    std::string row;
    size_t pos = 0;
    while (pos < value.size()) {
        const size_t end = value.find(' ', pos);
        const auto word = value.substr(pos, end == std::string::npos ? end : end - pos);
        const auto candidate = row.empty() ? word : row + ' ' + word;
        if (!row.empty() && width(d, candidate, scale, px) > max_width) {
            result.push_back(row);
            row = word;
        } else row = candidate;
        if (end == std::string::npos) break;
        pos = end + 1;
    }
    if (!row.empty()) result.push_back(row);
    if (result.size() > 2) {
        result.resize(2);
        while (!result[1].empty() && width(d, result[1] + "...", scale, px) > max_width) {
            result[1].pop_back();
            while (!result[1].empty() &&
                (static_cast<unsigned char>(result[1].back()) & 0xC0) == 0x80) result[1].pop_back();
        }
        result[1] += "...";
    }
    return result;
}

void draw_music_note(const vise_draw_api_v1* d, float center, float top, float scale) {
    if (!d->draw_rect || !d->draw_line) return;
    auto layer = [&](float offset, float r, float g, float b, float a) {
        const float x = center - 16.f * scale + offset;
        const float y = top + offset;
        d->draw_line(d->ctx, x + 11.f * scale, y + 25.f * scale,
                     x + 11.f * scale, y + 4.f * scale, r, g, b, a, 3.5f * scale);
        d->draw_line(d->ctx, x + 30.f * scale, y + 20.f * scale,
                     x + 30.f * scale, y - 1.f * scale, r, g, b, a, 3.5f * scale);
        d->draw_line(d->ctx, x + 11.f * scale, y + 4.f * scale,
                     x + 30.f * scale, y - 1.f * scale, r, g, b, a, 5.f * scale);
        d->draw_rect(d->ctx, x, y + 23.f * scale, 13.f * scale, 9.f * scale,
                     r, g, b, a, 4.5f * scale);
        d->draw_rect(d->ctx, x + 19.f * scale, y + 18.f * scale, 13.f * scale, 9.f * scale,
                     r, g, b, a, 4.5f * scale);
    };
    layer(1.5f * scale, 0, 0, 0, .4f);
    layer(0, 1, 1, 1, 1);
}

void VISE_CALL on_hud(void*, const vise_draw_api_v1* d) {
    if (!d || d->size < offsetof(vise_draw_api_v1, draw_text_px) || !d->draw_text || !d->measure_text) return;
    const ULONGLONG now = GetTickCount64();
    const ULONGLONG tick = last_tick_ms.load(std::memory_order_acquire);
    if (game_paused.load(std::memory_order_acquire) ||
        cutscene_playing.load(std::memory_order_acquire) ||
        vise_menu_open.load(std::memory_order_acquire) ||
        !tick || now - tick > 750) return;
    if (!karaoke_enabled.load(std::memory_order_acquire) ||
        !active.load(std::memory_order_acquire)) return;
    char text[sizeof(shown)]{};
    ULONGLONG changed_ms = 0;
    LineTiming timing{};
    ULONGLONG sample_ms = 0;
    std::array<WordTiming, 128> words{};
    size_t word_count = 0;
    AcquireSRWLockShared(&line_lock);
    std::memcpy(text, shown, sizeof(text));
    changed_ms = shown_changed_ms;
    timing = shown_timing;
    sample_ms = shown_sample_ms;
    word_count = shown_word_count;
    if (word_count) std::memcpy(words.data(), shown_words.data(),
        word_count * sizeof(WordTiming));
    ReleaseSRWLockShared(&line_lock);
    if (!text[0]) return;
    const bool is_note = std::strcmp(text, "\xE2\x99\xAA") == 0;
    bind_ui();
    const float scale = d->viewport_height / 1080.f;
    const float size = 1.7f * scale;
    const float px = 40.f * scale;
    const float center = d->viewport_width * .5f;
    const float top = d->viewport_height * .032f + 50.f * scale;
    if (is_note) { draw_music_note(d, center, top, scale); return; }
    static std::string cached_text;
    static float cached_width = 0, cached_height = 0;
    static std::vector<std::string> cached_rows;
    static std::vector<float> cached_row_widths;
    static std::vector<size_t> cached_row_starts;
    static std::vector<std::vector<std::pair<size_t, float>>> cached_prefixes;
    static std::vector<VisualWord> cached_visual_words;
    static float total_width = 0;
    if (cached_text != text || cached_width != d->viewport_width || cached_height != d->viewport_height) {
        cached_text = text;
        cached_width = d->viewport_width;
        cached_height = d->viewport_height;
        cached_rows = wrap(d, cached_text, size, px);
        cached_row_widths.clear();
        cached_row_starts.clear();
        cached_prefixes.clear();
        cached_visual_words.clear();
        total_width = 0;
        size_t row_cursor = 0;
        for (size_t row_index = 0; row_index < cached_rows.size(); ++row_index) {
            const auto& row = cached_rows[row_index];
            const size_t found = cached_text.find(row, row_cursor);
            const size_t start = found == std::string::npos ? row_cursor : found;
            cached_row_starts.push_back(start);
            row_cursor = start + row.size();
            const float row_width = width(d, row, size, px);
            cached_row_widths.push_back(row_width);
            std::vector<std::pair<size_t, float>> prefixes;
            for (size_t end = 0; end < row.size();) {
                ++end;
                while (end < row.size() && (static_cast<unsigned char>(row[end]) & 0xC0) == 0x80) ++end;
                prefixes.emplace_back(end, width(d, row.substr(0, end), size, px));
            }
            auto prefix_width = [&](size_t offset) {
                float result = 0;
                for (const auto& prefix : prefixes) {
                    if (prefix.first > offset) break;
                    result = prefix.second;
                }
                return result;
            };
            for (size_t begin = 0; begin < row.size();) {
                while (begin < row.size() && row[begin] == ' ') ++begin;
                if (begin >= row.size()) break;
                const size_t end = row.find(' ', begin);
                const size_t stop = end == std::string::npos ? row.size() : end;
                cached_visual_words.push_back({row_index, total_width + prefix_width(begin),
                    total_width + prefix_width(stop), row.substr(begin, stop - begin)});
                begin = stop;
            }
            total_width += row_width;
            cached_prefixes.push_back(std::move(prefixes));
        }
    }
    const float step = 50.f * scale;
    const uint64_t clock_ms = GetTickCount64();
    const uint64_t sampled_at = timing.sample_tick_ms ? timing.sample_tick_ms : sample_ms;
    const uint64_t since_sample = clock_ms >= sampled_at ? std::min<uint64_t>(clock_ms - sampled_at, 1000) : 0;
    uint64_t position = timing.position_ms;
    float target_width = total_width;
    if (timing.end_ms > timing.start_ms && timing.position_ms >= timing.start_ms) {
        position = std::min(timing.position_ms + since_sample, timing.end_ms);
        const float progress = std::clamp(static_cast<float>(position - timing.start_ms) /
            static_cast<float>(timing.end_ms - timing.start_ms), 0.f, 1.f);
        target_width = total_width * progress;
    }
    auto width_at_byte = [&](size_t offset) {
        float before = 0;
        for (size_t row = 0; row < cached_rows.size(); ++row) {
            const size_t start = cached_row_starts[row];
            if (offset <= start) return before;
            if (offset >= start + cached_rows[row].size()) {
                before += cached_row_widths[row];
                continue;
            }
            float within = 0;
            for (const auto& prefix : cached_prefixes[row]) {
                if (prefix.first > offset - start) break;
                within = prefix.second;
            }
            return before + within;
        }
        return before;
    };
    float word_pulse = 0.f;
    size_t text_words = 0;
    bool in_word = false;
    for (const unsigned char ch : cached_text) {
        const bool space = ch == ' ' || ch == '\t' || ch == '\n';
        if (!space && !in_word) ++text_words;
        in_word = !space;
    }
    // A line timestamp (or one span covering a whole sentence) cannot locate
    // a held word. Show the line without a misleading left-to-right sweep.
    const bool word_timed = word_count && word_count >= text_words;
    if (!word_timed) target_width = total_width;
    if (word_timed) {
        size_t completed_byte = 0;
        for (size_t word_index = 0; word_index < word_count; ++word_index) {
            const auto& word = words[word_index];
            if (word.end_byte > cached_text.size() || word.start_byte > word.end_byte ||
                word.end_ms <= word.start_ms) { break; }
            if (position < word.start_ms) { target_width = width_at_byte(completed_byte); break; }
            if (position < word.end_ms) {
                if (position >= word.start_ms) {
                    word_pulse = std::max(0.f, 1.f -
                        static_cast<float>(position - word.start_ms) / 280.f);
                }
                const float word_progress = static_cast<float>(position - word.start_ms) /
                    static_cast<float>(word.end_ms - word.start_ms);
                const float left = width_at_byte(static_cast<size_t>(word.start_byte));
                const float right = width_at_byte(static_cast<size_t>(word.end_byte));
                target_width = left + (right - left) * word_progress;
                break;
            }
            completed_byte = static_cast<size_t>(word.end_byte);
            target_width = width_at_byte(completed_byte);
        }
    }
    static ULONGLONG sweep_generation = 0;
    static uint64_t previous_position = 0;
    static float previous_width = 0;
    static ULONGLONG previous_frame_ms = 0;
    if (sweep_generation != changed_ms || position + 750 < previous_position) {
        previous_width = 0;
        sweep_generation = changed_ms;
    }
    // Let the highlight recover when Windows corrects a slightly early media
    // position. A one-way clamp left it ahead until the next lyric line.
    if (target_width < previous_width && previous_frame_ms && clock_ms >= previous_frame_ms) {
        const float correction = std::clamp(static_cast<float>(clock_ms - previous_frame_ms) / 100.f,
            0.f, 1.f);
        target_width = previous_width + (target_width - previous_width) * correction;
    }
    target_width = std::clamp(target_width, 0.f, total_width);
    previous_width = target_width;
    previous_position = position;
    previous_frame_ms = clock_ms;
    const VisualWord* active_visual = nullptr;
    for (const auto& visual : cached_visual_words) {
        if (target_width > visual.start_width && target_width < visual.end_width) {
            active_visual = &visual;
            break;
        }
    }
    float preceding_width = 0;
    for (size_t i = 0; i < cached_rows.size(); ++i) {
        const float y = top + step * static_cast<float>(i);
        const auto line = view(cached_rows[i].c_str());
        const float row_width = cached_row_widths[i];
        const float sweep_width = std::clamp(target_width - preceding_width, 0.f, row_width);
        preceding_width += row_width;
        auto draw = [&](float x, float yy, float r, float g, float b, float a) {
            if (d->size >= offsetof(vise_draw_api_v1, draw_text_px) + sizeof(d->draw_text_px) &&
                d->draw_text_px) {
                d->draw_text_px(d->ctx, x, yy, line, px, 2, r, g, b, a, VISE_TEXT_ALIGN_CENTER);
            } else if (ui.draw_text_px) {
                ui.draw_text_px(ui.ctx, x, yy, cached_rows[i].c_str(), px, 2,
                                r, g, b, a, VISE_TEXT_ALIGN_CENTER);
            } else {
                d->draw_text(d->ctx, x, yy, line, size, r, g, b, a, VISE_TEXT_ALIGN_CENTER);
            }
        };
        draw(center + scale, y + scale, 0, 0, 0, .35f);
        draw(center, y, .55f, .55f, .55f, .7f);
        const bool can_clip = d->size >= offsetof(vise_draw_api_v1, pop_clip_rect) +
            sizeof(d->pop_clip_rect) && d->push_clip_rect && d->pop_clip_rect;
        if (sweep_width <= 0) continue;
        if (can_clip) d->push_clip_rect(d->ctx, center - row_width * .5f, y - 4.f * scale,
                                       sweep_width, px + 12.f * scale);
        if (can_clip) {
            draw(center, y, 1, 1, 1, 1);
            d->pop_clip_rect(d->ctx);
            if (sweep_width > 1.f * scale && sweep_width < row_width - 1.f * scale) {
                const float edge_x = center - row_width * .5f + sweep_width;
                const float halo = .10f + .14f * word_pulse;
                const float radius = (1.2f + .5f * word_pulse) * scale;
                d->push_clip_rect(d->ctx, edge_x - 11.f * scale, y - 4.f * scale,
                                  16.f * scale, px + 12.f * scale);
                draw(center - radius, y, 1, 1, 1, halo);
                draw(center + radius, y, 1, 1, 1, halo);
                d->pop_clip_rect(d->ctx);
            }
            if (active_visual && active_visual->row == i && d->draw_text_px) {
                const float row_base = preceding_width - row_width;
                const float word_start = active_visual->start_width - row_base;
                const float word_end = active_visual->end_width - row_base;
                const float phase = std::clamp((sweep_width - word_start) /
                    std::max(1.f, word_end - word_start), 0.f, 1.f);
                const float pulse = 4.f * phase * (1.f - phase);
                const float left = center - row_width * .5f;
                const float word_center = left + (word_start + word_end) * .5f;
                const float edge = left + sweep_width;
                const float clip_left = left + word_start - 5.f * scale;
                const float word_y = y - 3.f * scale * pulse;
                const float word_px = px * (1.f + .10f * pulse);
                d->push_clip_rect(d->ctx, clip_left, y - 8.f * scale,
                    std::max(0.f, edge - clip_left + 2.f * scale), px + 20.f * scale);
                const auto word_text = view(active_visual->text.c_str());
                d->draw_text_px(d->ctx, word_center + scale, word_y + scale, word_text,
                    word_px, 2, 0, 0, 0, .22f, VISE_TEXT_ALIGN_CENTER);
                d->draw_text_px(d->ctx, word_center, word_y, word_text,
                    word_px, 2, 1, 1, 1, .85f, VISE_TEXT_ALIGN_CENTER);
                d->pop_clip_rect(d->ctx);
            }
        } else {
            const auto& row = cached_rows[i];
            size_t best = 0;
            for (const auto& prefix : cached_prefixes[i]) {
                if (prefix.second > sweep_width) break;
                best = prefix.first;
            }
            if (best) {
                const std::string prefix = row.substr(0, best);
                const auto part = view(prefix.c_str());
                const float left = center - row_width * .5f;
                if (d->size >= offsetof(vise_draw_api_v1, draw_text_px) + sizeof(d->draw_text_px) &&
                    d->draw_text_px) d->draw_text_px(d->ctx, left, y, part, px, 2, 1, 1, 1, 1, VISE_TEXT_ALIGN_LEFT);
                else if (ui.draw_text_px) ui.draw_text_px(ui.ctx, left, y, prefix.c_str(), px, 2,
                    1, 1, 1, 1, VISE_TEXT_ALIGN_LEFT);
                else d->draw_text(d->ctx, left, y, part, size, 1, 1, 1, 1, VISE_TEXT_ALIGN_LEFT);
            }
        }
        if (d->draw_rect && sweep_width > 1.f * scale && sweep_width < row_width - 1.f * scale) {
            const float edge_x = center - row_width * .5f + sweep_width;
            d->draw_rect(d->ctx, edge_x - 15.f * scale, y + 39.f * scale,
                22.f * scale, 3.f * scale, 1, 1, 1,
                .62f + .18f * word_pulse, 1.5f * scale);
        }
    }
}

HMODULE load_beside(HMODULE module) {
    wchar_t file[MAX_PATH]{};
    if (module && GetModuleFileNameW(module, file, MAX_PATH)) {
        wchar_t* end = wcsrchr(file, L'\\');
        if (end) {
            wcscpy_s(end + 1, MAX_PATH - static_cast<size_t>(end + 1 - file), L"pear_karaoke_prototype.dll");
            if (auto h = LoadLibraryW(file)) return h;
        }
    }
    return nullptr;
}

HMODULE load_engine() {
    HMODULE self = nullptr;
    GetModuleHandleExW(GET_MODULE_HANDLE_EX_FLAG_FROM_ADDRESS | GET_MODULE_HANDLE_EX_FLAG_UNCHANGED_REFCOUNT,
        reinterpret_cast<LPCWSTR>(&load_engine), &self);
    if (auto h = load_beside(self)) return h;
    // VISE can shadow-copy the ASI; its core module still has the original plugin path.
    if (auto h = load_beside(GetModuleHandleW(L"vise_core.dll"))) return h;
    return LoadLibraryW(L"plugins\\pear_karaoke_prototype.dll");
}
}

VISE_PLUGIN_ENTRY(const vise_host_api_v1* api, vise_plugin_info_v1* info) {
    if (!vise_host_compatible(api) || !info) return VISE_ERR_ABI_MISMATCH;
    host = api;
    *info = {sizeof(*info), VISE_ABI_MAJOR, VISE_ABI_MINOR,
        view("Pear Karaoke HUD"), view("0.1.0"), view("Pear Karaoke contributors")};
    engine = load_engine();
    if (!engine) return VISE_ERR_UNAVAILABLE;
    auto start = reinterpret_cast<Start>(GetProcAddress(engine, "pear_karaoke_start"));
    stop = reinterpret_cast<Stop>(GetProcAddress(engine, "pear_karaoke_stop"));
    copy_line = reinterpret_cast<CopyLine>(GetProcAddress(engine, "pear_karaoke_copy_line"));
    copy_state = reinterpret_cast<CopyState>(GetProcAddress(engine, "pear_karaoke_copy_state"));
    copy_state_v2 = reinterpret_cast<CopyStateV2>(GetProcAddress(engine, "pear_karaoke_copy_state_v2"));
    if (!start || !stop || !copy_line || !start()) { FreeLibrary(engine); engine = nullptr; return VISE_ERR_UNAVAILABLE; }
    if (api->register_tick(api->ctx, on_tick, nullptr, &tick_handle) != VISE_OK) {
        stop(); FreeLibrary(engine); engine = nullptr; return VISE_ERR_UNAVAILABLE;
    }
    if (api->register_hud(api->ctx, on_hud, nullptr, &hud_handle) != VISE_OK) {
        api->unregister_tick(api->ctx, tick_handle);
        stop(); FreeLibrary(engine); engine = nullptr; return VISE_ERR_UNAVAILABLE;
    }
    if (api->subscribe_event) {
        api->subscribe_event(api->ctx, view("pear_karaoke:enabled"), on_control_event,
            nullptr, &event_enabled_handle);
    }
    update_worker = CreateThread(nullptr, 0, check_release, nullptr, 0, nullptr);
    return VISE_OK;
}

VISE_PLUGIN_SHUTDOWN(const vise_host_api_v1* api) {
    if (update_worker) { WaitForSingleObject(update_worker, INFINITE); CloseHandle(update_worker); update_worker = nullptr; }
    if (vise_handle_valid(event_enabled_handle)) api->unsubscribe_event(api->ctx, event_enabled_handle);
    if (vise_handle_valid(hud_handle)) api->unregister_hud(api->ctx, hud_handle);
    if (vise_handle_valid(tick_handle)) api->unregister_tick(api->ctx, tick_handle);
    active.store(false, std::memory_order_release);
    karaoke_enabled.store(true, std::memory_order_release);
    game_paused.store(false, std::memory_order_release);
    cutscene_playing.store(false, std::memory_order_release);
    vise_menu_open.store(false, std::memory_order_release);
    last_tick_ms.store(0, std::memory_order_release);
    newer_version.store(0, std::memory_order_release);
    wheel_reported = false; wheel_reported_at = 0;
    if (stop) stop();
    if (engine) FreeLibrary(engine);
    engine = nullptr; host = nullptr; stop = nullptr; copy_line = nullptr; copy_state = nullptr;
    copy_state_v2 = nullptr; shown_word_count = 0;
    ui = {}; ui_checked = false;
    tick_handle = {}; hud_handle = {}; event_enabled_handle = {};
}
