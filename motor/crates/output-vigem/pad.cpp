// One virtual Xbox 360 pad, over the client published by the author of the driver.
#define NOMINMAX
#define WIN32_LEAN_AND_MEAN
#include <windows.h>
#include <ViGEm/Client.h>
#include <atomic>
#include <new>
#include <thread>
struct Pad {
    PVIGEM_CLIENT client = nullptr;
    PVIGEM_TARGET target = nullptr;
    std::atomic<bool> closing{false};
    std::atomic<uint32_t> motors{0};
    std::thread listener;
};
// The notifications of the client keep a detached thread that may outlive the pad. This one
// waits for the same request, but always ends before anything is released.
static void listen(Pad* p) {
    for (int failures = 0; failures < 20 && !p->closing;) {
        XUSB_OUTPUT_DATA out{};
        if (VIGEM_SUCCESS(vigem_target_x360_get_output(p->client, p->target, &out))) {
            p->motors = (uint32_t(out.LargeMotor) << 8) | out.SmallMotor;
            failures = 0;
        } else {
            p->motors = 0;
            failures++;
            if (!p->closing) Sleep(50);
        }
    }
    p->motors = 0;
}
extern "C" void pf_vigem_close(Pad* p) {
    p->closing = true;
    // Removing the pad also ends the request of the listener.
    if (p->target && vigem_target_is_attached(p->target)) vigem_target_remove(p->client, p->target);
    if (p->listener.joinable()) p->listener.join();
    if (p->client) vigem_disconnect(p->client);
    if (p->target) vigem_target_free(p->target);
    if (p->client) vigem_free(p->client);
    delete p;
}
extern "C" uint32_t pf_vigem_open(Pad** out) {
    auto p = new(std::nothrow) Pad;
    if (!p) return VIGEM_ERROR_BUS_ACCESS_FAILED;
    auto error = VIGEM_ERROR_BUS_ACCESS_FAILED;
    p->client = vigem_alloc();
    if (p->client) error = vigem_connect(p->client);
    if (VIGEM_SUCCESS(error)) {
        p->target = vigem_target_x360_alloc();
        error = p->target ? vigem_target_add(p->client, p->target) : VIGEM_ERROR_INVALID_TARGET;
    }
    if (VIGEM_SUCCESS(error)) {
        try { p->listener = std::thread(listen, p); }
        catch (...) { error = VIGEM_ERROR_BUS_ACCESS_FAILED; }
    }
    if (!VIGEM_SUCCESS(error)) { pf_vigem_close(p); return error; }
    *out = p;
    return VIGEM_ERROR_NONE;
}
extern "C" uint32_t pf_vigem_send(Pad* p, uint16_t buttons, const uint8_t* triggers, const int16_t* axes) {
    XUSB_REPORT r;
    r.wButtons = buttons;
    r.bLeftTrigger = triggers[0]; r.bRightTrigger = triggers[1];
    r.sThumbLX = axes[0]; r.sThumbLY = axes[1]; r.sThumbRX = axes[2]; r.sThumbRY = axes[3];
    return vigem_target_x360_update(p->client, p->target, r);
}
extern "C" uint32_t pf_vigem_motors(Pad* p) { return p->motors; }
