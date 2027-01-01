// The font, the OBS page, the page for exports and the list of bosses, packed into the program.
static const unsigned char font[] = {
#embed "res/EBGaramond-Medium.ttf"
};
static const unsigned char overlay[] = {
#embed "res/overlay.html"
};
static const unsigned char page[] = {
#embed "res/export.html"
};
static const unsigned char bosses[] = {
#embed "res/bosses.txt"
};
const unsigned char *erbc_font(void) { return font; }
unsigned int erbc_font_size(void) { return sizeof font; }
const unsigned char *erbc_overlay(void) { return overlay; }
unsigned int erbc_overlay_size(void) { return sizeof overlay; }
const unsigned char *erbc_page(void) { return page; }
unsigned int erbc_page_size(void) { return sizeof page; }
const unsigned char *erbc_bosses(void) { return bosses; }
unsigned int erbc_bosses_size(void) { return sizeof bosses; }
const unsigned short *erbc_class_name(void) { return (const unsigned short *)L"EldenRingBossCounter"; }
