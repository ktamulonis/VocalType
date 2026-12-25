#define NOMINMAX
#include <windows.h>
#include <UIAutomation.h>
#include <wrl/client.h>
#include <string>
#include <vector>
using Microsoft::WRL::ComPtr;

static std::wstring wide(const char *s) {
    int n = MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, s, -1, nullptr, 0);
    if (n <= 1) return {};
    std::wstring text(n, 0);
    MultiByteToWideChar(CP_UTF8, MB_ERR_INVALID_CHARS, s, -1, text.data(), n);
    text.pop_back();
    return text;
}
extern "C" bool copy_result(const char *s) {
    auto text = wide(s);
    if (text.empty()) return false;
    size_t size = (text.size()+1)*sizeof(wchar_t);
    HGLOBAL memory = GlobalAlloc(GMEM_MOVEABLE, size);
    if (!memory) return false;
    void *buffer = GlobalLock(memory);
    if (!buffer) { GlobalFree(memory); return false; }
    memcpy(buffer, text.c_str(), size);
    GlobalUnlock(memory);
    bool ok = false;
    HWND owner = GetActiveWindow();
    if (owner && OpenClipboard(owner)) {
        ok = EmptyClipboard() && SetClipboardData(CF_UNICODETEXT, memory);
        CloseClipboard();
    }
    if (!ok) GlobalFree(memory);
    return ok;
}
// Desktop microphone permission is enforced by WASAPI at stream open.
extern "C" bool microphone(bool) { return true; }
extern "C" bool trusted(bool) { return true; }
extern "C" void open_accessibility() {}

struct Target {
    HWND window{};
    DWORD pid{};
    ComPtr<IUIAutomationElement> field;
    ComPtr<IUIAutomationTextRange> caret;
};
// Only the serial dictation thread owns UI Automation and its ranges.
static thread_local Target saved;
static thread_local ComPtr<IUIAutomation> automation;

static bool supported(DWORD pid, bool &code) {
    HANDLE process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, FALSE, pid);
    if (!process) return false;
    wchar_t path[MAX_PATH];
    DWORD len = MAX_PATH;
    BOOL ok = QueryFullProcessImageNameW(process, 0, path, &len);
    CloseHandle(process);
    if (!ok) return false;
    auto name = wcsrchr(path, L'\\');
    if (!name) return false;
    code = !_wcsicmp(name+1, L"Code.exe");
    for (auto app : {L"notepad.exe", L"firefox.exe", L"chrome.exe", L"msedge.exe",
                     L"slack.exe", L"WINWORD.EXE", L"OUTLOOK.EXE", L"Teams.exe",
                     L"ms-teams.exe", L"RobloxStudioBeta.exe", L"Code.exe"}) {
        if (!_wcsicmp(name+1, app)) return true;
    }
    return false;
}
static bool inspect(Target &t) {
    bool code = false;
    t.window = GetForegroundWindow();
    if (!t.window || !GetWindowThreadProcessId(t.window,&t.pid) || !supported(t.pid,code)) return false;
    BOOL password = TRUE, enabled = FALSE, focused = FALSE;
    CONTROLTYPEID type = 0;
    if (FAILED(automation->GetFocusedElement(&t.field)) || !t.field ||
        FAILED(t.field->get_CurrentControlType(&type)) ||
        (type != UIA_EditControlTypeId && type != UIA_DocumentControlTypeId) ||
        FAILED(t.field->get_CurrentIsPassword(&password)) || password ||
        FAILED(t.field->get_CurrentIsEnabled(&enabled)) || !enabled ||
        FAILED(t.field->get_CurrentHasKeyboardFocus(&focused)) || !focused) return false;
    // Some Chromium controls are hosted by a renderer process. Check the
    // actual focused UIA element belongs to this foreground window's tree.
    HWND root = nullptr;
    ComPtr<IUIAutomationTreeWalker> walker;
    if (FAILED(automation->get_RawViewWalker(&walker)) || !walker) return false;
    auto node = t.field;
    for (int i=0; node && i<40; ++i) {
        UIA_HWND handle{};
        if (SUCCEEDED(node->get_CurrentNativeWindowHandle(&handle)) && handle) {
            root = GetAncestor(reinterpret_cast<HWND>(handle), GA_ROOT);
            break;
        }
        ComPtr<IUIAutomationElement> parent;
        if (FAILED(walker->GetParentElement(node.Get(), &parent))) return false;
        node = std::move(parent);
    }
    if (root != t.window) return false;
    // Never treat an integrated terminal's hidden input as a Monaco editor.
    if (code) {
        BSTR raw = nullptr;
        if (FAILED(t.field->get_CurrentClassName(&raw)) || !raw) return false;
        std::wstring classes = L" " + std::wstring(raw) + L" ";
        SysFreeString(raw);
        if (classes.find(L" inputarea ") == std::wstring::npos &&
            classes.find(L" native-edit-context ") == std::wstring::npos) return false;
    }
    ComPtr<IUIAutomationTextPattern> pattern;
    ComPtr<IUIAutomationTextRangeArray> ranges;
    int count = 0, extent = 0;
    if (FAILED(t.field->GetCurrentPatternAs(UIA_TextPatternId,IID_PPV_ARGS(&pattern))) || !pattern ||
        FAILED(pattern->GetSelection(&ranges)) || !ranges ||
        FAILED(ranges->get_Length(&count)) || count != 1 ||
        FAILED(ranges->GetElement(0,&t.caret)) || !t.caret ||
        FAILED(t.caret->CompareEndpoints(TextPatternRangeEndpoint_Start,t.caret.Get(),
            TextPatternRangeEndpoint_End,&extent)) || extent) return false;
    VARIANT value{};
    HRESULT hr = t.caret->GetAttributeValue(UIA_IsReadOnlyAttributeId,&value);
    bool writable = SUCCEEDED(hr) && value.vt == VT_BOOL && !value.boolVal;
    VariantClear(&value);
    return writable && t.window == GetForegroundWindow();
}
extern "C" bool capture() {
    saved = {};
    static thread_local HRESULT init = CoInitializeEx(nullptr,COINIT_MULTITHREADED);
    if (FAILED(init)) return false;
    if (!automation && FAILED(CoCreateInstance(__uuidof(CUIAutomation),nullptr,
        CLSCTX_INPROC_SERVER,IID_PPV_ARGS(&automation)))) return false;
    Target candidate;
    if (!inspect(candidate)) return false;
    saved = std::move(candidate);
    return true;
}
extern "C" int commit_text(const char *s) {
    Target original = std::move(saved);
    saved = {};
    if (!s || !original.caret) return 13;
    auto text = wide(s);
    if (text.empty() || text.size()>4096) return 13;
    std::vector<INPUT> events;
    for (wchar_t c : text) {
        if (c<32 || c==127 || c==0x2028 || c==0x2029) return 13;
        INPUT key{};
        key.type = INPUT_KEYBOARD;
        key.ki.wScan = c;
        key.ki.dwFlags = KEYEVENTF_UNICODE;
        events.push_back(key);
        key.ki.dwFlags |= KEYEVENTF_KEYUP;
        events.push_back(key);
    }
    Target now;
    BOOL same = FALSE, equal = FALSE;
    if (!inspect(now) || original.window != now.window || original.pid != now.pid ||
        FAILED(automation->CompareElements(original.field.Get(),now.field.Get(),&same)) || !same ||
        FAILED(original.caret->Compare(now.caret.Get(),&equal)) || !equal) return 13;
    for (int key : {VK_CONTROL,VK_MENU,VK_SHIFT,VK_LWIN,VK_RWIN})
        if (GetAsyncKeyState(key)&0x8000) return 13;
    if (GetForegroundWindow()!=now.window) return 13;
    UINT sent = SendInput(static_cast<UINT>(events.size()),events.data(),sizeof(INPUT));
    return sent == events.size() ? 14 : (sent ? 3 : 13);
}
