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
static const char *triggers[] = {"CTRL+LOGO+space","CTRL+ALT+d","CTRL+ALT+x"};
static GDBusConnection *bus;
static gchar *request, *session;
static void (*shortcut)(int,bool);
static bool bound, registered;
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
    if(*old){
        registered=false;
        reset_session();
    }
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
// GTK may already have contacted a portal on the shared bus. The host
// registry requires Register to be the first portal call on this peer.
static GDBusConnection *shortcut_bus(void) {
    g_autofree char *address=g_dbus_address_get_for_bus_sync(G_BUS_TYPE_SESSION,NULL,NULL);
    if(!address)return NULL;
    return g_dbus_connection_new_for_address_sync(address,
        G_DBUS_CONNECTION_FLAGS_AUTHENTICATION_CLIENT |
        G_DBUS_CONNECTION_FLAGS_MESSAGE_BUS_CONNECTION,NULL,NULL,NULL);
}
static bool register_app(GDBusConnection *connection) {
    g_autoptr(GError) error=NULL;
    g_autoptr(GVariant) reply=g_dbus_connection_call_sync(connection,BUS,PATH,
        "org.freedesktop.host.portal.Registry","Register",
        g_variant_new("(sa{sv})","com.ktamulonis.vocaltype",NULL),
        G_VARIANT_TYPE_UNIT,G_DBUS_CALL_FLAGS_NONE,3000,NULL,&error);
    if(reply)return true;
    // Older portals infer identity from the desktop launcher.
    if(g_error_matches(error,G_DBUS_ERROR,G_DBUS_ERROR_UNKNOWN_METHOD) ||
       g_error_matches(error,G_DBUS_ERROR,G_DBUS_ERROR_UNKNOWN_INTERFACE))return true;
    g_autofree char *line=g_strdup_printf("VocalType shortcut registration failed: %s",error->message);
    describe(line);
    return false;
}
void bind_shortcuts(void) {
    if(!bus){describe("No session bus. Start VocalType from Plasma.");return;}
    if(request || session)return;
    if(!registered)registered=register_app(bus);
    if(!registered)return;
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
    // A previous window can report focus loss after the next field gains focus.
    if(event->detail1 || event->source==focus){
        ++generation;
        g_set_object(&focus,(event->detail1 ? event->source : NULL));
    }
    g_boxed_free(ATSPI_TYPE_EVENT,event);
}
void linux_setup(void (*cb)(int,bool)) {
    shortcut=cb;
    if (atspi_init()==0) {
        atspi_set_timeout(250,500);
        AtspiEventListener *listener=atspi_event_listener_new(track_focus,NULL,NULL);
        listening=atspi_event_listener_register(listener,"object:state-changed:focused",NULL);
    }
    bus=shortcut_bus();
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
    for(int i=0;node && i<96;i++){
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
            !g_strv_contains(names,"xterm") &&
            (g_strv_contains(names,"inputarea") || g_strv_contains(names,"native-edit-context") ||
             g_strv_contains(names,"ProseMirror") || g_strv_contains(names,"monaco-inputbox"));
    }
    return !strcmp(proc,"kate") || !strcmp(proc,"kwrite") || !strcmp(proc,"firefox") ||
        !strcmp(proc,"chrome") || !strcmp(proc,"chromium") || !strcmp(proc,"slack");
}
static const char *flatpak_app(const char *cg){
    const char *app=strrchr(cg,'/');
    if(!app)return NULL;
    const char *mapped=NULL;
    if(g_str_has_prefix(app,"/app-flatpak-com.google.Chrome-"))mapped="chrome";
    if(g_str_has_prefix(app,"/app-flatpak-org.chromium.Chromium-"))mapped="chromium";
    if(g_str_has_prefix(app,"/app-flatpak-org.mozilla.firefox-"))mapped="firefox";
    if(g_str_has_prefix(app,"/app-flatpak-com.visualstudio.code-"))mapped="code";
    if(g_str_has_prefix(app,"/app-flatpak-com.slack.Slack-"))mapped="slack";
    return mapped;
}
// Firefox exposes contenteditable divs without an explicit textbox role as sections.
static bool firefox_editor(const char *proc,const char *tag){
    return !g_strcmp0(proc,"firefox") && !g_strcmp0(tag,"div");
}
static bool browser_search_field(const char *proc,const char *tag,const char *type){
    if(strcmp(proc,"chrome") && strcmp(proc,"chromium") && strcmp(proc,"firefox"))return false;
    return !g_strcmp0(tag,"textarea") || (!g_strcmp0(tag,"input") &&
        (!g_strcmp0(type,"search") || !g_strcmp0(type,"text")));
}
static bool inspect(AtspiAccessible *field,int *pos,int *length){
    if(!field || field!=focus || !listening)return false;
    atspi_accessible_clear_cache(field);
    AtspiRole role=atspi_accessible_get_role(field,NULL);
    if(role!=ATSPI_ROLE_TEXT && role!=ATSPI_ROLE_ENTRY && role!=ATSPI_ROLE_SECTION && role!=ATSPI_ROLE_COMBO_BOX)return false;
    guint pid=atspi_accessible_get_process_id(field,NULL);
    g_autofree char *path=g_strdup_printf("/proc/%u/comm",pid);
    g_autofree char *proc=NULL;
    if(!g_file_get_contents(path,&proc,NULL,NULL))return false;
    g_strchomp(proc);
    // Flatpak exports the accessibility peer via a per-app D-Bus proxy.
    if(!strcmp(proc,"xdg-dbus-proxy")){
        g_autofree char *cgpath=g_strdup_printf("/proc/%u/cgroup",pid);
        g_autofree char *cg=NULL;
        if(!g_file_get_contents(cgpath,&cg,NULL,NULL))return false;
        const char *mapped=flatpak_app(cg);
        if(!mapped)return false;
        g_free(proc);
        proc=g_strdup(mapped);
    }
    g_autoptr(GHashTable) attrs=NULL;
    if(role==ATSPI_ROLE_SECTION || role==ATSPI_ROLE_COMBO_BOX || !strcmp(proc,"code")){
        attrs=atspi_accessible_get_attributes(field,NULL);
        // Firefox can return an empty attribute map on first access to a new field.
        // Refresh only this object. Never substitute a newly focused destination.
        if(!strcmp(proc,"firefox") && (!attrs || !g_hash_table_lookup(attrs,"tag"))){
            g_clear_pointer(&attrs,g_hash_table_unref);
            atspi_accessible_clear_cache(field);
            attrs=atspi_accessible_get_attributes(field,NULL);
        }
    }
#ifndef VT_HOLD_HELPER
    if(role==ATSPI_ROLE_SECTION)return false;
#endif
    if(role==ATSPI_ROLE_COMBO_BOX && (!attrs || !browser_search_field(proc,
        g_hash_table_lookup(attrs,"tag"),g_hash_table_lookup(attrs,"text-input-type"))))return false;
    if(role==ATSPI_ROLE_SECTION && (!attrs || !firefox_editor(proc,g_hash_table_lookup(attrs,"tag"))))return false;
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
    bool supported=edit!=NULL;
#ifdef VT_HOLD_HELPER
    supported=supported || !strcmp(proc,"code") || !strcmp(proc,"chrome") ||
        !strcmp(proc,"chromium") || !strcmp(proc,"slack");
#endif
    ok=supported && text && atspi_text_get_n_selections(text,&err)==0 && !err;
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
#ifdef VT_HOLD_HELPER
// Firefox sections report a paragraph index instead of the inline caret.
// Let Firefox handle the paste at its actual cursor.
// Never retry a failed direct edit, which might have partially succeeded.
bool paste_target(void) {
    int pos=0,length=0;
    if(!target || target!=focus || saved_generation!=generation)return false;
    AtspiAccessible *field=g_object_ref(target);
    AtspiEditableText *edit=atspi_accessible_get_editable_text_iface(field);
    bool ok=(!edit || atspi_accessible_get_role(field,NULL)==ATSPI_ROLE_SECTION) && inspect(field,&pos,&length) && pos==caret && length==count &&
        saved_generation==generation && field==focus && field==target;
    g_clear_object(&edit);
    g_object_unref(field);
    return ok;
}
#endif
int commit_text(const char *s) {
    AtspiAccessible *field=g_steal_pointer(&target);
    if(!field)return 13;
    int pos=0,length=0,result=13;
    if(atspi_accessible_get_role(field,NULL)!=ATSPI_ROLE_SECTION && s && *s && g_utf8_validate(s,-1,NULL) && inspect(field,&pos,&length) &&
        pos==caret && length==count && saved_generation==generation && field==focus){
        AtspiEditableText *edit=atspi_accessible_get_editable_text_iface(field);
        if(edit){
            result=atspi_editable_text_insert_text(edit,pos,s,strlen(s),NULL)?14:3;
            g_object_unref(edit);
        }
    }
    g_object_unref(field);return result;
}
