/*
 * air/OS Mobile: what the host needs from the Mobile Kit for the touch
 * layout (the Rust side's touch module draws it with egui). The same file is
 * in each Craft's host.
 *
 * - The window's presentation follows MobileShell: PrepareWindow at its
 *   creation and B_MOBILE_VIEW_CHANGED after; the host tells the interface
 *   with an event, lifts the window's size limits while it is mobile, and
 *   shows the shell's keyboard only while the interface has a text field
 *   with the focus (the canvas view is input method aware then).
 * - The kit's touch target size and skin colours, for the interface's bars.
 * - A native ActionSheet whose answer (the item's index, or -1 when it was
 *   dismissed) comes back to the window, and the kit's toast.
 */

#ifndef CRAFT_MOBILE_H
#define CRAFT_MOBILE_H

#include "mobile-kit/MobileKit.h"

#include <MessageRunner.h>

#include <stdint.h>
#include <string.h>


namespace craft_mobile {


// Sent to the sheet's owner window: "sheet" (the interface's id for it) and
// "index" (the item chosen, -1 when dismissed).
const uint32 kSheetChoice = 'cMsc';
// Posted to the window: "text" whether the interface has a text field with
// the focus (without it: look again, see FollowTextFocus).
const uint32 kTextFocus = 'cMtf';


// How many colours ExportSkin writes: touch/chrome.rs's SKIN_COLORS.
const int32 kSkinColors = 24;


static inline void
PutColor(uint8_t*& out, rgb_color color)
{
	*out++ = color.red;
	*out++ = color.green;
	*out++ = color.blue;
	*out++ = color.alpha;
}


// The kit's current skin as kSkinColors RGBA colours, in the order of the
// Rust Skin's fields; returns whether it is the dark one (graphite).
static inline int32_t
ExportSkin(uint8_t* out)
{
	const BMobileKit::Skin& skin = BMobileKit::CurrentSkin();
	PutColor(out, skin.barTop);
	PutColor(out, skin.barBottom);
	PutColor(out, skin.barHighlight);
	PutColor(out, skin.barEdge);
	PutColor(out, skin.controlTop);
	PutColor(out, skin.controlBottom);
	PutColor(out, skin.controlBorder);
	PutColor(out, skin.controlText);
	PutColor(out, skin.controlEmboss);
	PutColor(out, skin.pressedTop);
	PutColor(out, skin.pressedBottom);
	PutColor(out, skin.selectedTop);
	PutColor(out, skin.selectedBottom);
	PutColor(out, skin.selectedText);
	PutColor(out, skin.selectedEmboss);
	PutColor(out, skin.fieldBackground);
	PutColor(out, skin.fieldBorder);
	PutColor(out, skin.fieldText);
	PutColor(out, skin.fieldPlaceholder);
	PutColor(out, skin.pageTop);
	PutColor(out, skin.pageBottom);
	PutColor(out, skin.pageText);
	PutColor(out, skin.pageSecondary);
	PutColor(out, skin.stage);
	return BMobileKit::IsDarkSkin() ? 1 : 0;
}


// An ActionSheet that always answers its owner: the index of the item tapped
// or -1 when it goes away without one (Cancel, Escape, a tap above it).
class AnsweringSheet : public BMobileKit::ActionSheet {
public:
	AnsweringSheet(BWindow* owner, int32 id, const char* title)
		:
		BMobileKit::ActionSheet(owner, title),
		fOwner(owner),
		fId(id),
		fCount(0),
		fAnswered(false)
	{
	}

	void AddItem(const char* label, bool destructive)
	{
		BMessage choice(kSheetChoice);
		choice.AddInt32("sheet", fId);
		choice.AddInt32("index", fCount++);
		AddAction(label, choice, destructive
			? BMobileKit::B_ACTION_DESTRUCTIVE : BMobileKit::B_ACTION_DEFAULT);
	}

	virtual void MessageReceived(BMessage* message)
	{
		if (message->what == 'mVok') {
			int32 index = message->GetInt32("index", -1);
			if (index >= 0 && index < fCount)
				fAnswered = true;
		}
		BMobileKit::ActionSheet::MessageReceived(message);
	}

	virtual bool QuitRequested()
	{
		if (!fAnswered) {
			fAnswered = true;
			BMessage none(kSheetChoice);
			none.AddInt32("sheet", fId);
			none.AddInt32("index", -1);
			fOwner.SendMessage(&none);
		}
		return true;
	}

private:
	BMessenger fOwner;
	int32 fId;
	int32 fCount;
	bool fAnswered;
};


// Opens a sheet over a locked window: items one per line; a line starting
// with '!' is a destructive (red) item.
static inline void
OpenSheet(BWindow* owner, int32 id, const char* title, const char* items)
{
	AnsweringSheet* sheet = new AnsweringSheet(owner, id,
		title != NULL ? title : "");
	const char* line = items != NULL ? items : "";
	while (*line != '\0') {
		const char* end = strchr(line, '\n');
		size_t length = end != NULL ? (size_t)(end - line) : strlen(line);
		BString label(line, length);
		bool destructive = label.StartsWith("!");
		if (destructive)
			label.Remove(0, 1);
		if (label.Length() > 0)
			sheet->AddItem(label.String(), destructive);
		if (end == NULL)
			break;
		line = end + 1;
	}
	sheet->Open();
}


// The size limits a window had on the desktop, lifted while it is mobile so
// the shell can make it fill the space between its panels.
struct SizeLimits {
	float minWidth, maxWidth, minHeight, maxHeight;
	bool saved;

	SizeLimits() : minWidth(0), maxWidth(0), minHeight(0), maxHeight(0),
		saved(false) {}

	void Lift(BWindow* window)
	{
		if (!saved) {
			window->GetSizeLimits(&minWidth, &maxWidth, &minHeight,
				&maxHeight);
			saved = true;
		}
		window->SetSizeLimits(0, 32768, 0, 32768);
	}

	void Restore(BWindow* window)
	{
		if (!saved)
			return;
		window->SetSizeLimits(minWidth, maxWidth, minHeight, maxHeight);
		saved = false;
	}
};


// Makes `view` input method aware (the shell's keyboard comes up while it
// has the focus) or not, and tells input_server at once if it has the focus.
static inline void
SetKeyboardWanted(BView* view, bool wanted)
{
	uint32 flags = view->Flags();
	bool aware = (flags & B_INPUT_METHOD_AWARE) != 0;
	if (aware == wanted)
		return;
	view->SetFlags(wanted ? flags | B_INPUT_METHOD_AWARE
		: flags & ~B_INPUT_METHOD_AWARE);
	if (view->IsFocus()) {
		view->MakeFocus(false);
		view->MakeFocus(true);
	}
}


// Shows or hides the shell's keyboard for `view` as the interface's text
// focus says. The keyboard shrinks the window, so it comes up only once the
// tap that put the caret in a field has been handled: a moment after the
// focus came (`settled`, a kTextFocus without "text" sent back later) and
// with no button down. Otherwise the release would land on an interface
// laid out again for the shorter window, and drag what was tapped.
static inline void
FollowTextFocus(BWindow* window, BView* view, bool text, bool settled)
{
	BPoint where;
	uint32 buttons = 0;
	view->GetMouse(&where, &buttons, false);
	bool aware = (view->Flags() & B_INPUT_METHOD_AWARE) != 0;
	if (text && !aware && (!settled || buttons != 0)) {
		BMessage again(kTextFocus);
		again.AddBool("settled", true);
		BMessageRunner::StartSending(BMessenger(window), &again, 150000, 1);
		return;
	}
	SetKeyboardWanted(view, text);
}


}	// namespace craft_mobile


#endif	// CRAFT_MOBILE_H
