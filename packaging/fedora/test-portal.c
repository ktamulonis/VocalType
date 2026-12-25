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
    shortcut=receive;
    session=g_strdup("/test/session");
    event("Activated",session,"hold");
    g_assert_cmpint(held,==,0);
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
