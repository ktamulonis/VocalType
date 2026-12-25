// GTK, AT-SPI and portal callbacks run on Tauri's GTK main context.
#include <gtk/gtk.h>
#include <atspi/atspi.h>
#include <stdbool.h>
#include <unistd.h>
#include <string.h>

#define BUS "org.freedesktop.portal.Desktop"
#define PATH "/org/freedesktop/portal/desktop"
#define GLOBAL "org.freedesktop.portal.GlobalShortcuts"
static const char *ids[] = {"hold","toggle","cancel"};
static const char *labels[] = {"Hold to dictate","Start or stop dictation","Cancel dictation"};
static const char *triggers[] = {"CTRL+ALT+space","CTRL+ALT+d","CTRL+ALT+x"};
static GDBusConnection *bus;
static gchar *request, *session;
static void (*shortcut)(int,bool);
static bool bound;
static guint request_timer;
static GMutex status_lock;
static char *status_line;
static void describe(const char *line){
    g_mutex_lock(&status_lock);
    g_free(status_line);
    status_line=g_strdup(line);
    g_mutex_unlock(&status_lock);
}
void shortcut_status(char *out,size_t len){
    g_mutex_lock(&status_lock);
    g_strlcpy(out,status_line?status_line:"Click Set up KDE shortcuts to activate dictation for this session.",len);
    g_mutex_unlock(&status_lock);
}
static void show_bindings(GVariant *list){
    g_auto(GStrv) keys=g_new0(char*,4);
    for(int i=0;i<3;i++)keys[i]=g_strdup("check Plasma settings");
    GVariantIter it;
    const char *id;
    GVariant *opts;
    g_variant_iter_init(&it,list);
    while(g_variant_iter_next(&it,"(&s@a{sv})",&id,&opts)){
        const char *trigger=NULL;
        if(g_variant_lookup(opts,"trigger_description","&s",&trigger) && *trigger)
            for(int i=0;i<3;i++)if(!strcmp(id,ids[i])){
                g_free(keys[i]);
                keys[i]=g_strdup(trigger);
            }
        g_variant_unref(opts);
    }
    g_autofree char *line=g_strdup_printf("Hold: %s · Toggle: %s · Cancel: %s",keys[0],keys[1],keys[2]);
    describe(line);
}
static AtspiAccessible *focus, *target;
static int caret, count;
static guint generation, saved_generation;
static bool listening;

static void reset_session(void) {
    g_clear_handle_id(&request_timer,g_source_remove);
    g_clear_pointer(&request,g_free);
    g_clear_pointer(&session,g_free);
    bound = false;
    describe("Shortcuts inactive. Retry setup or check the KDE Global Shortcuts portal.");
    shortcut(-1,false);
}
static void owner_changed(GDBusConnection *c, const gchar *sender, const gchar *p,
    const gchar *iface, const gchar *name, GVariant *args, gpointer data) {
    const char *service,*old,*current;
    g_variant_get(args,"(&s&s&s)",&service,&old,&current);
    if(*old) reset_session();
}
static void portal_signal(GDBusConnection *c,const gchar *sender,const gchar *p,
    const gchar *iface,const gchar *name,GVariant *args,gpointer data) {
    if (!session) return;
    if (!strcmp(name,"Closed")) {
        if (!strcmp(p,session)) reset_session();
        return;
    }
    if (bound && !strcmp(name,"ShortcutsChanged")){
        const char *handle;
        g_variant_get_child(args,0,"&o",&handle);
        if(!strcmp(handle,session)){
            g_autoptr(GVariant) list=g_variant_get_child_value(args,1);
            show_bindings(list);
        }
        return;
    }
    if (!bound || (strcmp(name,"Activated") && strcmp(name,"Deactivated"))) return;
    const char *handle,*id;
    g_variant_get_child(args,0,"&o",&handle);
    g_variant_get_child(args,1,"&s",&id);
    if (strcmp(handle,session)) return;
    for(int i=0;i<3;i++) if (!strcmp(ids[i],id)) shortcut(i,!strcmp(name,"Activated"));
}
static gboolean expire_request(gpointer data){
    request_timer=0;
    if(request)g_dbus_connection_call(bus,BUS,request,"org.freedesktop.portal.Request","Close",
        NULL,NULL,G_DBUS_CALL_FLAGS_NONE,2000,NULL,NULL,NULL);
    reset_session();
    describe("No reply from KDE. Check for a hidden permission dialog, then retry.");
    return G_SOURCE_REMOVE;
}
static void send_request(const char *method,GVariant *args) {
    // The method only returns a request path. User consent is asynchronous.
    g_autoptr(GError) error=NULL;
    GVariant *reply = g_dbus_connection_call_sync(bus,BUS,PATH,GLOBAL,method,args,
        G_VARIANT_TYPE("(o)"),G_DBUS_CALL_FLAGS_NONE,5000,NULL,&error);
    if(!reply){
        reset_session();
        g_autofree char *remote=g_dbus_error_get_remote_error(error);
        g_autofree char *line=g_strdup_printf("KDE %s failed (%s). Check xdg-desktop-portal-kde and restart VocalType.",
            method,remote?remote:"no reply");
        describe(line);
        return;
    }
    request_timer=g_timeout_add_seconds(90,expire_request,NULL);
    g_variant_get(reply,"(o)",&request);
    g_variant_unref(reply);
}
static void response(GDBusConnection *c,const gchar *sender,const gchar *p,
    const gchar *iface,const gchar *name,GVariant *args,gpointer data) {
    if(!request || strcmp(p,request)) return;
    g_clear_handle_id(&request_timer,g_source_remove);
    g_clear_pointer(&request,g_free);
    guint code;
    g_autoptr(GVariant) values=NULL;
    g_variant_get(args,"(u@a{sv})",&code,&values);
    if(code){
        bool binding=session!=NULL;
        reset_session();
        describe(code==1?"KDE shortcut setup cancelled. Click setup to retry.":
            binding?"KDE refused shortcut binding. Check Plasma shortcut settings.":"KDE could not create a shortcut session. Launch from the KDE Applications menu.");
        return;
    }
    if(session) {
        g_autoptr(GVariant) shortcuts=g_variant_lookup_value(values,"shortcuts",G_VARIANT_TYPE("a(sa{sv})"));
        if(!shortcuts || !g_variant_n_children(shortcuts)){reset_session();return;}
        show_bindings(shortcuts);
        bound=true;
        shortcut(-1,true);
        return;
    }
    if(!g_variant_lookup(values,"session_handle","s",&session) || !g_variant_is_object_path(session)){
        reset_session();return;
    }
    GVariantBuilder list;
    g_variant_builder_init(&list,G_VARIANT_TYPE("a(sa{sv})"));
    for(int i=0;i<3;i++) {
        GVariantBuilder opts;
        g_variant_builder_init(&opts,G_VARIANT_TYPE_VARDICT);
        g_variant_builder_add(&opts,"{sv}","description",g_variant_new_string(labels[i]));
        g_variant_builder_add(&opts,"{sv}","preferred_trigger",g_variant_new_string(triggers[i]));
        g_variant_builder_add(&list,"(sa{sv})",ids[i],&opts);
    }
    GVariantBuilder options;
    g_variant_builder_init(&options,G_VARIANT_TYPE_VARDICT);
    g_autofree char *token=g_strdup_printf("vtbind%u",g_random_int());
    g_variant_builder_add(&options,"{sv}","handle_token",g_variant_new_string(token));
    describe("Approve the shortcuts in Plasma. Check behind this window.");
    send_request("BindShortcuts",g_variant_new("(oa(sa{sv})sa{sv})",session,&list,"",&options));
}
void bind_shortcuts(void) {
    if(!bus){describe("No session bus. Start VocalType from Plasma.");return;}
    if(request || session)return;
    describe("Waiting for KDE shortcut approval…");
    GVariantBuilder opts;
    g_variant_builder_init(&opts,G_VARIANT_TYPE_VARDICT);
    g_autofree char *token = g_strdup_printf("vt%u",g_random_int());
    g_autofree char *handle=g_strdup_printf("vtcreate%u",g_random_int());
    g_variant_builder_add(&opts,"{sv}","handle_token",g_variant_new_string(handle));
    g_variant_builder_add(&opts,"{sv}","session_handle_token",g_variant_new_string(token));
    send_request("CreateSession",g_variant_new("(a{sv})",&opts));
}
static void track_focus(AtspiEvent *event,void *unused) {
    ++generation;
    g_clear_object(&focus);
    if(event->detail1 && event->source) focus=g_object_ref(event->source);
    g_boxed_free(ATSPI_TYPE_EVENT,event);
}
void linux_setup(void (*cb)(int,bool)) {
    shortcut=cb;
    if (atspi_init()==0) {
        atspi_set_timeout(250,500);
        AtspiEventListener *listener=atspi_event_listener_new(track_focus,NULL,NULL);
        listening=atspi_event_listener_register(listener,"object:state-changed:focused",NULL);
    }
    bus=g_bus_get_sync(G_BUS_TYPE_SESSION,NULL,NULL);
    if(!bus)return;
    g_dbus_connection_signal_subscribe(bus,BUS,"org.freedesktop.portal.Request","Response",NULL,NULL,0,response,NULL,NULL);
    g_dbus_connection_signal_subscribe(bus,BUS,GLOBAL,NULL,PATH,NULL,0,portal_signal,NULL,NULL);
    g_dbus_connection_signal_subscribe(bus,BUS,"org.freedesktop.portal.Session","Closed",NULL,NULL,0,portal_signal,NULL,NULL);
    g_dbus_connection_signal_subscribe(bus,"org.freedesktop.DBus","org.freedesktop.DBus","NameOwnerChanged","/org/freedesktop/DBus",BUS,0,owner_changed,NULL,NULL);
}
bool trusted(bool prompt) {return listening;}
bool microphone(bool prompt) {return true;} // CPAL reports device/open errors on activation.
void open_accessibility(void) {}
bool copy_result(const char *text) {
    if(!text || !*text) return false;
    GtkClipboard *clip=gtk_clipboard_get(GDK_SELECTION_CLIPBOARD);
    if(!clip)return false;
    gtk_clipboard_set_text(clip,text,-1);
    return true;
}
static bool active_window(AtspiAccessible *field){
    AtspiAccessible *node=g_object_ref(field);
    for(int i=0;node && i<32;i++){
        AtspiRole role=atspi_accessible_get_role(node,NULL);
        if(role==ATSPI_ROLE_FRAME || role==ATSPI_ROLE_WINDOW){
            atspi_accessible_clear_cache(node);
            AtspiStateSet *states=atspi_accessible_get_state_set(node);
            bool ok=states && atspi_state_set_contains(states,ATSPI_STATE_ACTIVE);
            g_clear_object(&states);g_object_unref(node);return ok;
        }
        AtspiAccessible *parent=atspi_accessible_get_parent(node,NULL);
        g_object_unref(node);node=parent;
    }
    g_clear_object(&node);return false;
}
// VS Code exposes the integrated terminal as a text control too.
static bool allowed_field(const char *proc,const char *classes){
#ifdef VT_TEST_FIELD
    return !strcmp(proc,"vt-field-test");
#endif
    if(!strcmp(proc,"code")){
        if(!classes)return false;
        g_auto(GStrv) tokens=g_strsplit_set(classes," \t\n\r",-1);
        const gchar *const *names=(const gchar *const *)tokens;
        return !g_strv_contains(names,"xterm-helper-textarea") &&
            (g_strv_contains(names,"inputarea") || g_strv_contains(names,"native-edit-context"));
    }
    return !strcmp(proc,"kate") || !strcmp(proc,"kwrite") || !strcmp(proc,"firefox") ||
        !strcmp(proc,"chrome") || !strcmp(proc,"chromium") || !strcmp(proc,"slack");
}
static bool inspect(AtspiAccessible *field,int *pos,int *length){
    if(!field || field!=focus || !listening)return false;
    atspi_accessible_clear_cache(field);
    AtspiRole role=atspi_accessible_get_role(field,NULL);
    if(role!=ATSPI_ROLE_TEXT && role!=ATSPI_ROLE_ENTRY)return false;
    guint pid=atspi_accessible_get_process_id(field,NULL);
    g_autofree char *path=g_strdup_printf("/proc/%u/comm",pid);
    g_autofree char *proc=NULL;
    if(!g_file_get_contents(path,&proc,NULL,NULL))return false;
    g_strchomp(proc);
    g_autoptr(GHashTable) attrs=NULL;
    if(!strcmp(proc,"code"))attrs=atspi_accessible_get_attributes(field,NULL);
    if(!allowed_field(proc,attrs ? g_hash_table_lookup(attrs,"class") : NULL))return false;
    AtspiStateSet *states=atspi_accessible_get_state_set(field);
    bool ok=states && atspi_state_set_contains(states,ATSPI_STATE_FOCUSED) &&
        atspi_state_set_contains(states,ATSPI_STATE_EDITABLE) &&
        atspi_state_set_contains(states,ATSPI_STATE_ENABLED) &&
        !atspi_state_set_contains(states,ATSPI_STATE_DEFUNCT);
    g_clear_object(&states);
    if(!ok || !active_window(field))return false;
    AtspiEditableText *edit=atspi_accessible_get_editable_text_iface(field);
    AtspiText *text=atspi_accessible_get_text_iface(field);
    g_autoptr(GError) err=NULL;
    ok=edit && text && atspi_text_get_n_selections(text,&err)==0 && !err;
    if(ok)*pos=atspi_text_get_caret_offset(text,&err);
    if(ok && !err)*length=atspi_text_get_character_count(text,&err);
    g_clear_object(&text);g_clear_object(&edit);
    return ok && !err && *pos>=0 && *pos<=*length;
}
bool capture(void) {
    g_clear_object(&target);
    if(!focus)return false;
    target=g_object_ref(focus);saved_generation=generation;
    if(inspect(target,&caret,&count) && saved_generation==generation)return true;
    g_clear_object(&target);return false;
}
int commit_text(const char *s) {
    AtspiAccessible *field=g_steal_pointer(&target);
    if(!field)return 13;
    int pos=0,length=0,result=13;
    if(s && *s && g_utf8_validate(s,-1,NULL) && inspect(field,&pos,&length) &&
        pos==caret && length==count && saved_generation==generation && field==focus){
        AtspiEditableText *edit=atspi_accessible_get_editable_text_iface(field);
        if(edit){
            result=atspi_editable_text_insert_text(edit,pos,s,strlen(s),NULL)?14:3;
            g_object_unref(edit);
        }
    }
    g_object_unref(field);return result;
}
