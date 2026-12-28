// Target-only preflight using the pinned upstream predicate. Loads vocabularies,
// with zero model weights and no decoder contexts.
#include "ggml-backend.h"
#include "llama.h"
#include "speculative.h"

#include <charconv>
#include <cstdint>
#include <filesystem>
#include <iostream>
#include <memory>
#include <string_view>

namespace {
struct backend_session {
    explicit backend_session(const char * library_directory) {
        ggml_backend_load_all_from_path(library_directory);
        llama_backend_init();
    }

    ~backend_session() { llama_backend_free(); }
};

using model_ptr = std::unique_ptr<llama_model, decltype(&llama_model_free)>;

model_ptr load_vocabulary(const char * path) {
    auto params = llama_model_default_params();
    params.vocab_only = true;
    params.load_mode = LLAMA_LOAD_MODE_NONE;
    params.n_gpu_layers = 0;
    return model_ptr{llama_model_load_from_file(path, params), llama_model_free};
}

bool fits_decoder(const llama_model * model, int32_t context) {
    return llama_model_has_decoder(model) && !llama_model_has_encoder(model)
        && llama_vocab_n_tokens(llama_model_get_vocab(model)) > 0
        && context <= llama_model_n_ctx_train(model);
}
}

int main(int argc, char ** argv) {
    if (argc != 5) {
        std::cerr << "usage: qualification-speculative LIBRARIES TARGET_GGUF DRAFT_GGUF CONTEXT_TOKENS\n";
        return 1;
    }

    int32_t context = 0;
    const std::string_view argument(argv[4]);
    const auto parsed = std::from_chars(argument.data(), argument.data() + argument.size(), context);
    if (parsed.ec != std::errc{} || parsed.ptr != argument.data() + argument.size() || context <= 0) {
        std::cerr << "invalid requested context size\n";
        return 1;
    }

    std::error_code io_error;
    const bool same_artifact = std::filesystem::equivalent(argv[2], argv[3], io_error);
    if (io_error || same_artifact) {
        std::cerr << "supply distinct local target and draft artifacts\n";
        return 1;
    }

    const backend_session backend(argv[1]);
    const auto target = load_vocabulary(argv[2]);
    const auto draft = load_vocabulary(argv[3]);
    if (!target || !draft) {
        std::cerr << "unable to load both native vocabularies\n";
        return 1;
    }

    const bool target_fits = fits_decoder(target.get(), context);
    const bool draft_fits = fits_decoder(draft.get(), context);
    const bool vocab_compatible = common_speculative_are_compatible(target.get(), draft.get());
    std::cout << std::boolalpha
              << "{\"probe\":\"independent_draft_vocabulary\",\"execution_enabled\":false"
              << ",\"requested_context_tokens\":" << context
              << ",\"target_context_train\":" << llama_model_n_ctx_train(target.get())
              << ",\"draft_context_train\":" << llama_model_n_ctx_train(draft.get())
              << ",\"target_decoder_context_eligible\":" << target_fits
              << ",\"draft_decoder_context_eligible\":" << draft_fits
              << ",\"vocabulary_compatible\":" << vocab_compatible << "}\n";
    return target_fits && draft_fits && vocab_compatible ? 0 : 2;
}
