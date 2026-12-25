// No keyboard access. Drive the native adapter with synthetic portal events.
#include "../../src-tauri/linux.c"
static int held, released, disconnected;
static void receive(int index,bool active){
    if(index==-1 && !active) disconnected++;
    if(index==0 && active) held++;
    if(index==0 && !active) released++;
}
static void event(const char *name,const char *path,const char *id){
    GVariant *args=g_variant_ref_sink(g_variant_new("(osta{sv})",path,id,(guint64)1,NULL));
    portal_signal(NULL,BUS,PATH,GLOBAL,name,args,NULL);
    g_variant_unref(args);
}
int main(void){
    g_assert_true(allowed_field("firefox",NULL));
    g_assert_true(allowed_field("slack",NULL));
    g_assert_true(allowed_field("code","inputarea monaco-mouse-cursor-text"));
    g_assert_true(allowed_field("code","native-edit-context"));
    g_assert_false(allowed_field("code",NULL));
    g_assert_false(allowed_field("code","xterm-helper-textarea"));
    g_assert_false(allowed_field("code","other-inputarea"));
    g_assert_false(allowed_field("konsole","inputarea"));
    shortcut=receive;
    session=g_strdup("/test/session");
    event("Activated",session,"hold");
    g_assert_cmpint(held,==,0);
    GVariantBuilder dict;
    g_variant_builder_init(&dict,G_VARIANT_TYPE_VARDICT);
    g_variant_builder_add(&dict,"{sv}","trigger_description",g_variant_new_string("Meta+D"));
    GVariantBuilder shortcuts;
    g_variant_builder_init(&shortcuts,G_VARIANT_TYPE("a(sa{sv})"));
    g_variant_builder_add(&shortcuts,"(sa{sv})","toggle",&dict);
    g_autoptr(GVariant) list=g_variant_ref_sink(g_variant_builder_end(&shortcuts));
    show_bindings(list);
    char status[512];
    shortcut_status(status,sizeof(status));
    g_assert_nonnull(strstr(status,"Toggle: Meta+D"));
    g_assert_nonnull(strstr(status,"Hold: check Plasma settings"));
    bound=true;
    event("Activated","/wrong","hold");
    event("Activated",session,"unknown");
    event("Activated",session,"hold");
    event("Deactivated",session,"hold");
    g_assert_cmpint(held,==,1);
    g_assert_cmpint(released,==,1);
    portal_signal(NULL,BUS,session,NULL,"Closed",NULL,NULL);
    g_assert(!bound && !session && disconnected==1);
    g_assert(!capture());
    g_assert_cmpint(commit_text("Café"),==,13);
    g_print("Portal event filtering, close and missing focus passed\n");
}
