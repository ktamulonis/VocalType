#define VT_TEST_FIELD
// Run only in an isolated Xvfb session. A second process owns the GTK fixture.
#include "../../src-tauri/linux.c"
static gboolean check(gpointer unused){
    if(!focus)return TRUE;
    if(!capture())return TRUE;
    if(commit_text("Café")!=14 || commit_text("duplicate")!=13)exit(2);
    g_print("Requested one edit with bridge disabled in client\n");
    gtk_main_quit();
    return FALSE;
}
static void changed(GtkEditable *widget,gpointer unused){
    if(!strcmp(gtk_entry_get_text(GTK_ENTRY(widget)),"Café")){
        g_print("GTK fixture verified exact insertion\n");
        gtk_main_quit();
    }
}
int main(int argc,char **argv){
    gtk_init(&argc,&argv);
    if(argc==1){
        linux_setup(NULL);
        if(!listening)return 3;
        g_timeout_add(100,check,NULL);
    }else{
        GtkWidget *window=gtk_window_new(GTK_WINDOW_TOPLEVEL);
        GtkWidget *entry=gtk_entry_new();
        gtk_container_add(GTK_CONTAINER(window),entry);
        g_signal_connect(entry,"changed",G_CALLBACK(changed),NULL);
        gtk_widget_show_all(window);
        gtk_widget_grab_focus(entry);
        gtk_window_present(GTK_WINDOW(window));
        gdk_window_focus(gtk_widget_get_window(window),GDK_CURRENT_TIME);
    }
    gtk_main();
    return 0;
}
