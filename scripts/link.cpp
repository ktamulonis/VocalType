#include <llama.h>
#include <whisper.h>
#include <cstdio>
int main(int argc, char **argv) {
    if (argc != 2) return 2;
    llama_backend_init();
    auto p = whisper_context_default_params();
    p.use_gpu = false;
    auto ctx = whisper_init_from_file_with_params(argv[1], p);
    if (!ctx) return 1;
    puts(llama_print_system_info());
    whisper_free(ctx);
    llama_backend_free();
}
