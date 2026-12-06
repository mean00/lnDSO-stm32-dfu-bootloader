#include "lcd.h"
#include "ili9341_stm32_parallel8.h"
#include <stddef.h>
#include <stdint.h>

extern uint16_t ili_tftwidth;

extern "C"
{
#include "heatshrink_decoder.h"
}

#include "gfx/generated/dfu_usb_compressed.h"
#include "gfx/generated/dfu_usb_decl.h"

#include "gfx/generated/anim_1_compressed.h"
#include "gfx/generated/anim_1_decl.h"
#include "gfx/generated/anim_3_compressed.h"
#include "gfx/generated/anim_3_decl.h"
#include "gfx/generated/anim_5_compressed.h"
#include "gfx/generated/anim_5_decl.h"
#include "gfx/generated/anim_7_compressed.h"
#include "gfx/generated/anim_7_decl.h"
#include "gfx/generated/anim_9_compressed.h"
#include "gfx/generated/anim_9_decl.h"
#include "gfx/generated/anim_11_compressed.h"
#include "gfx/generated/anim_11_decl.h"
#include "gfx/generated/anim_13_compressed.h"
#include "gfx/generated/anim_13_decl.h"
#include "gfx/generated/anim_15_compressed.h"
#include "gfx/generated/anim_15_decl.h"
#include "gfx/generated/anim_17_compressed.h"
#include "gfx/generated/anim_17_decl.h"
#include "gfx/generated/anim_19_compressed.h"
#include "gfx/generated/anim_19_decl.h"
#include "gfx/generated/anim_21_compressed.h"
#include "gfx/generated/anim_21_decl.h"
#include "gfx/generated/anim_23_compressed.h"
#include "gfx/generated/anim_23_decl.h"

struct AnimFrame
{
    const uint8_t *data;
    uint16_t size;
};

static const AnimFrame anim_frames[] = {
    {anim_1, sizeof(anim_1)},   {anim_3, sizeof(anim_3)},   {anim_5, sizeof(anim_5)},   {anim_7, sizeof(anim_7)},
    {anim_9, sizeof(anim_9)},   {anim_11, sizeof(anim_11)}, {anim_13, sizeof(anim_13)}, {anim_15, sizeof(anim_15)},
    {anim_17, sizeof(anim_17)}, {anim_19, sizeof(anim_19)}, {anim_21, sizeof(anim_21)}, {anim_23, sizeof(anim_23)},
};

static heatshrink_decoder hsd;
static uint8_t anim_index = 0;

static void flush_mono_bytes(const uint8_t *buf, size_t count, uint16_t fg, uint16_t bg)
{
    uint16_t pixels[8];
    for (size_t i = 0; i < count; i++)
    {
        uint8_t b = buf[i];
        for (int bit = 7; bit >= 0; bit--)
        {
            pixels[7 - bit] = (b & (1U << bit)) ? fg : bg;
        }
        ili_sendWords(8, pixels);
    }
}

static void draw_compressed_bitmap(uint16_t x, uint16_t y, uint16_t w, uint16_t h, const uint8_t *compressed,
                                   size_t compressed_len, uint16_t fg, uint16_t bg)
{
    heatshrink_decoder_reset(&hsd);

    ili_set_address_window(x, y, x + w - 1, y + h - 1);
    ili_dataBegin();

    size_t sunk = 0;
    uint8_t out_buf[32];

    while (sunk < compressed_len)
    {
        size_t chunk_sunk = 0;
        heatshrink_decoder_sink(&hsd, const_cast<uint8_t *>(compressed + sunk), compressed_len - sunk, &chunk_sunk);
        sunk += chunk_sunk;

        HSD_poll_res pres;
        do
        {
            size_t out_len = 0;
            pres = heatshrink_decoder_poll(&hsd, out_buf, sizeof(out_buf), &out_len);
            if (out_len > 0)
                flush_mono_bytes(out_buf, out_len, fg, bg);
        } while (pres == HSDR_POLL_MORE);
    }

    HSD_finish_res fres = heatshrink_decoder_finish(&hsd);
    while (fres == HSDR_FINISH_MORE)
    {
        size_t out_len = 0;
        heatshrink_decoder_poll(&hsd, out_buf, sizeof(out_buf), &out_len);
        if (out_len > 0)
            flush_mono_bytes(out_buf, out_len, fg, bg);
        fres = heatshrink_decoder_finish(&hsd);
    }

    ili_dataEnd();
}

void lcdInit()
{
    ili_init();
    ili_rotate_display(0);
    ili_fill_screen(ILI_COLOR_BLACK);

    uint16_t logo_x = (ili_tftwidth - dfu_usb_width) / 2;
    draw_compressed_bitmap(logo_x, 60, dfu_usb_width, dfu_usb_height, dfu_usb, sizeof(dfu_usb), ILI_COLOR_WHITE,
                           ILI_COLOR_BLACK);
    anim_index = 0;
}

void lcdNextAnimFrame()
{
    const AnimFrame &frame = anim_frames[anim_index];
    uint16_t anim_x = (ili_tftwidth - anim_1_width) / 2;
    draw_compressed_bitmap(anim_x, 140, anim_1_width, anim_1_height, frame.data, frame.size, ILI_COLOR_WHITE,
                           ILI_COLOR_BLACK);
    anim_index++;
    if (anim_index >= sizeof(anim_frames) / sizeof(anim_frames[0]))
        anim_index = 0;
}
