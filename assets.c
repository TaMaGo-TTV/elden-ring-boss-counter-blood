// The font and the OBS page, packed into the program.
static const unsigned char font[] = {
#embed "res/EBGaramond-Medium.ttf"
};
static const unsigned char overlay[] = {
#embed "res/overlay.html"
};
const unsigned char *erbc_font(void) { return font; }
unsigned int erbc_font_size(void) { return sizeof font; }
const unsigned char *erbc_overlay(void) { return overlay; }
unsigned int erbc_overlay_size(void) { return sizeof overlay; }
const unsigned short *erbc_class_name(void) { return (const unsigned short *)L"EldenRingBossCounter"; }
