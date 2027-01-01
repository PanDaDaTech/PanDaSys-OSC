; Published IAT slots for the Windows XP compatibility shims (x86).
; Pairs with winxp_compat.c; placed ahead of the system import libraries.
;
; NOTE: with `.model flat, stdcall`, MASM prepends one leading underscore to every
; symbol name (even one that already starts with `_`). So `_imp__Foo@4` below is
; linked as `__imp__Foo@4`, which is exactly what rustc emits for dllimport stdcall
; references on i686 (including windows-link raw-dylib imports).
;
; YY-Thunks x86 already provides the __imp_ slots for FlsAlloc / FlsFree /
; FlsSetValue / FlsGetValue / SetThreadStackGuarantee / RegGetValueW, so those are
; intentionally NOT defined here (defining them again is LNK2005).

.386
.model flat, stdcall

EXTERN wall_CoTaskMemAlloc@4:PROC
EXTERN wall_CoTaskMemFree@4:PROC
EXTERN wall_CoCreateFreeThreadedMarshaler@8:PROC
EXTERN wall_SHCreateDataObject@24:PROC

PUBLIC _imp__CoTaskMemAlloc@4
PUBLIC _imp__CoTaskMemFree@4
PUBLIC _imp__CoCreateFreeThreadedMarshaler@8
PUBLIC _imp__SHCreateDataObject@24

.data
_imp__CoTaskMemAlloc@4                 DD OFFSET wall_CoTaskMemAlloc@4
_imp__CoTaskMemFree@4                  DD OFFSET wall_CoTaskMemFree@4
_imp__CoCreateFreeThreadedMarshaler@8  DD OFFSET wall_CoCreateFreeThreadedMarshaler@8
_imp__SHCreateDataObject@24            DD OFFSET wall_SHCreateDataObject@24
END
