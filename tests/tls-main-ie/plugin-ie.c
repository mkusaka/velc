__thread __attribute__((tls_model("initial-exec"))) int plugin_value=11;
int read_plugin_value(void){return plugin_value;}
