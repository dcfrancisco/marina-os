// Target qualification only. Uses the b12060 staging C++ ABI and never decodes.
#include "ggml-backend.h"
#include "llama-ext.h"
#include "llama.h"

#include <algorithm>
#include <array>
#include <charconv>
#include <cctype>
#include <iostream>
#include <limits>
#include <memory>
#include <set>
#include <stdexcept>
#include <string>
#include <string_view>
#include <vector>

namespace {
struct backend_session {
    explicit backend_session(const char * directory) {
        ggml_backend_load_all_from_path(directory);
        llama_backend_init();
    }
    ~backend_session() { llama_backend_free(); }
};

uint32_t positive(std::string_view text, uint32_t limit) {
    uint32_t value = 0;
    const auto result = std::from_chars(text.data(), text.data() + text.size(), value);
    if (result.ec != std::errc{} || result.ptr != text.data() + text.size() || value == 0 || value > limit) {
        throw std::runtime_error("invalid numeric probe setting");
    }
    return value;
}

size_t cache_budget(std::string_view text) {
    size_t value = 0;
    const auto result = std::from_chars(text.data(), text.data() + text.size(), value);
    if (result.ec != std::errc{} || result.ptr != text.data() + text.size()) {
        throw std::runtime_error("invalid cache budget");
    }
    return value;
}

bool safe_field(std::string_view value) {
    return !value.empty() && value.find_first_of("\t\r\n") == std::string_view::npos;
}

struct selected_device {
    ggml_backend_dev_t handle;
    std::string name;
    std::string identity;
};

selected_device select(const char * name, const std::string & family) {
    selected_device chosen{};
    for (size_t i = 0; i < ggml_backend_dev_count(); ++i) {
        auto * device = ggml_backend_dev_get(i);
        if (!device) {
            continue;
        }
        auto * registry = ggml_backend_dev_backend_reg(device);
        const auto * device_name = ggml_backend_dev_name(device);
        const auto * registry_name = registry ? ggml_backend_reg_name(registry) : nullptr;
        if (!device_name || !registry_name || std::string_view(device_name) != name) {
            continue;
        }
        std::string backend = registry_name;
        std::transform(backend.begin(), backend.end(), backend.begin(),
                [](unsigned char character) { return std::tolower(character); });
        if (backend != family) {
            continue;
        }
        ggml_backend_dev_props props{};
        ggml_backend_dev_get_props(device, &props);
        if (chosen.handle || props.type != GGML_BACKEND_DEVICE_TYPE_GPU ||
                !props.device_id || !safe_field(props.device_id)) {
            throw std::runtime_error("ambiguous device or missing dedicated GPU identity");
        }
        chosen = { device, name, props.device_id };
    }
    if (!chosen.handle || !safe_field(chosen.name)) {
        throw std::runtime_error("planned device not present in the verified backend");
    }
    return chosen;
}

void add(llama_memory_breakdown_data & sum, const llama_memory_breakdown_data & row) {
    const auto maximum = std::numeric_limits<size_t>::max();
    if (row.model > maximum - sum.model || row.context > maximum - sum.context ||
            row.compute > maximum - sum.compute) {
        throw std::runtime_error("native memory accounting overflow");
    }
    sum.model += row.model;
    sum.context += row.context;
    sum.compute += row.compute;
}

void write_memory(const llama_memory_breakdown_data & row) {
    std::cout << '\t' << row.model << '\t' << row.context << '\t' << row.compute << '\n';
}
} // namespace

int main(int argc, char ** argv) {
    try {
        // LIB_DIR MODEL BACKEND CONTEXT BATCH LAYERS CACHE_BYTES|none DEVICE SLOTS ...
        if (argc < 10 || argc > 40 || (argc - 8) % 2 != 0) {
            throw std::runtime_error("invalid ordered device/slot list");
        }
        const bool moe = std::string_view(argv[7]) != "none";
        const size_t cache_bytes = moe ? cache_budget(argv[7]) : 0;
        const std::string_view family(argv[3]);
        if (family != "cuda" && family != "vulkan") {
            throw std::runtime_error("sizing requires a supported dedicated CUDA or Vulkan GPU");
        }
        if ((moe && argc != 10) || (!moe && argc < 12)) {
            throw std::runtime_error("expected one GPU for MoE or two to sixteen for a dense split");
        }
        const auto context_tokens = positive(argv[4], 65536);
        const auto batch = positive(argv[5], 512);
        const auto layers = positive(argv[6], 4097);
        if (batch > context_tokens) {
            throw std::runtime_error("batch exceeds requested context");
        }
        const backend_session backend(argv[1]);
        if (llama_max_devices() != 16) {
            throw std::runtime_error("unexpected native split array width");
        }
        std::vector<selected_device> selected;
        std::vector<ggml_backend_dev_t> devices;
        std::array<float, 16> weights{};
        std::set<std::string> identities;
        uint32_t assigned = 0;
        for (int i = 8; i < argc; i += 2) {
            auto device = select(argv[i], argv[3]);
            if (!identities.insert(device.identity).second) {
                throw std::runtime_error("two planned devices resolve to the same physical identity");
            }
            const auto slots = positive(argv[i + 1], layers);
            assigned += slots;
            weights[devices.size()] = static_cast<float>(slots);
            devices.push_back(device.handle);
            selected.push_back(std::move(device));
        }
        if (assigned != layers) {
            throw std::runtime_error("split weights do not cover all offload slots");
        }
        devices.push_back(nullptr);

        auto parameters = llama_model_default_params();
        parameters.devices = devices.data();
        parameters.tensor_split = weights.data();
        parameters.split_mode = LLAMA_SPLIT_MODE_LAYER;
        parameters.n_gpu_layers = moe ? -1 : static_cast<int32_t>(layers);
        parameters.no_alloc = true;
        parameters.load_mode = LLAMA_LOAD_MODE_NONE;
        parameters.lazy_mode = LLAMA_LAZY_MODE_OFF;
        parameters.load_mtp = false;
        // Match the engine's host-expert override. Shared expert tensors and
        // routers stay under the ordinary layer placement rules.
        const std::array<llama_model_tensor_buft_override, 2> overrides = {{
            { "\\.ffn_(up|down|gate|gate_up)_(ch|)exps", ggml_backend_cpu_buffer_type() },
            { nullptr, nullptr },
        }};
        if (moe) {
            parameters.tensor_buft_overrides = overrides.data();
        }
        std::unique_ptr<llama_model, decltype(&llama_model_free)> model(
                llama_model_load_from_file(argv[2], parameters), llama_model_free);
        char architecture[32]{};
        if (!model || llama_model_meta_val_str(model.get(), "general.architecture", architecture, sizeof(architecture)) < 0 ||
                llama_model_n_devices(model.get()) != static_cast<int32_t>(selected.size())) {
            throw std::runtime_error("native model does not match the sizing plan");
        }
        const std::string_view arch(architecture);
        if (moe ? ((arch != "qwen2moe" && arch != "qwen3moe") || llama_model_n_expert(model.get()) <= 0)
                : (arch != "qwen3" || llama_model_n_layer(model.get()) + 1 != static_cast<int32_t>(layers))) {
            throw std::runtime_error("incompatible native architecture or offload layer count");
        }
        for (size_t i = 0; i < selected.size(); ++i) {
            if (llama_model_get_device(model.get(), static_cast<int>(i)) != selected[i].handle) {
                throw std::runtime_error("native model changed the planned device order");
            }
        }

        auto settings = llama_context_default_params();
        settings.n_ctx = context_tokens;
        settings.n_batch = batch;
        settings.n_ubatch = batch;
        settings.n_seq_max = 1;
        settings.n_outputs_max = 1;
        settings.n_outputs_max_per_seq = 1;
        settings.n_threads = 1;
        settings.n_threads_batch = 1;
        settings.moe_cache_size = cache_bytes;
        settings.type_k = GGML_TYPE_F16;
        settings.type_v = GGML_TYPE_F16;
        settings.offload_kqv = true;
        std::unique_ptr<llama_context, decltype(&llama_free)> context(
                llama_init_from_model(model.get(), settings), llama_free);
        if (!context) {
            throw std::runtime_error("native sizing context failed");
        }

        std::vector<llama_memory_breakdown_data> totals(selected.size());
        llama_memory_breakdown_data host{}, unattributed{};
        for (const auto & [buffer, row] : llama_get_memory_breakdown(context.get())) {
            if (ggml_backend_buft_is_host(buffer)) {
                add(host, row);
                continue;
            }
            auto * device = ggml_backend_buft_get_device(buffer);
            const auto owner = std::find_if(selected.begin(), selected.end(),
                    [&](const selected_device & candidate) { return candidate.handle == device; });
            if (owner == selected.end()) {
                add(unattributed, row);
            } else {
                add(totals[owner - selected.begin()], row);
            }
        }
        std::cout << "context\t" << llama_n_ctx(context.get()) << '\t'
                  << llama_n_batch(context.get()) << '\t' << llama_n_ubatch(context.get()) << '\n';
        for (size_t i = 0; i < selected.size(); ++i) {
            size_t free = 0, total = 0;
            const auto & device = selected[i];
            ggml_backend_dev_memory(device.handle, &free, &total);
            std::cout << "device\t" << device.name << '\t' << device.identity << '\t' << free << '\t' << total;
            write_memory(totals[i]);
        }
        std::cout << "host";
        write_memory(host);
        std::cout << "unattributed";
        write_memory(unattributed);
        return 0;
    } catch (const std::exception & error) {
        std::cerr << error.what() << '\n';
        return 1;
    }
}
