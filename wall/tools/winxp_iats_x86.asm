; Published IAT slots for the Windows XP compatibility shims (x86).
; Pairs with winxp_compat.c; placed ahead of kernel32/advapi32/ole32 import libraries.
;
; NOTE: with `.model flat, stdcall`, MASM prepends one leading underscore to every
; symbol name (even one that already starts with `_`). So `_imp_Foo` below is linked
; as `__imp_Foo`, and `_imp__Foo@4` is linked as `__imp__Foo@4`.
;
; Two naming families are exported:
;   * __imp__<Name>@<N>  - stdcall-decorated, referenced by classic import libraries / Rust std
;   * __imp_<Name>       - undecorated, referenced by `windows` crate raw-dylib (windows-link)
;     on i686; without these the linker falls back to combase.dll / shell32.dll.

.386
.model flat, stdcall

EXTERN wall_FlsAlloc@4:PROC
EXTERN wall_FlsFree@4:PROC
EXTERN wall_FlsSetValue@8:PROC
EXTERN wall_FlsGetValue@4:PROC
EXTERN wall_SetThreadStackGuarantee@4:PROC
EXTERN wall_RegGetValueW@28:PROC
EXTERN wall_CoTaskMemAlloc@4:PROC
EXTERN wall_CoTaskMemFree@4:PROC
EXTERN wall_CoCreateFreeThreadedMarshaler@8:PROC
EXTERN wall_SHCreateDataObject@24:PROC

PUBLIC _imp__FlsAlloc@4
PUBLIC _imp__FlsFree@4
PUBLIC _imp__FlsSetValue@8
PUBLIC _imp__FlsGetValue@4
PUBLIC _imp__SetThreadStackGuarantee@4
PUBLIC _imp__RegGetValueW@28
PUBLIC _imp__CoTaskMemAlloc@4
PUBLIC _imp__CoTaskMemFree@4
PUBLIC _imp__CoCreateFreeThreadedMarshaler@8
PUBLIC _imp__SHCreateDataObject@24

PUBLIC _imp_FlsAlloc
PUBLIC _imp_FlsFree
PUBLIC _imp_FlsSetValue
PUBLIC _imp_FlsGetValue
PUBLIC _imp_SetThreadStackGuarantee
PUBLIC _imp_RegGetValueW
PUBLIC _imp_CoTaskMemAlloc
PUBLIC _imp_CoTaskMemFree
PUBLIC _imp_CoCreateFreeThreadedMarshaler
PUBLIC _imp_SHCreateDataObject

.data
_imp__FlsAlloc@4                       DD OFFSET wall_FlsAlloc@4
_imp__FlsFree@4                        DD OFFSET wall_FlsFree@4
_imp__FlsSetValue@8                    DD OFFSET wall_FlsSetValue@8
_imp__FlsGetValue@4                    DD OFFSET wall_FlsGetValue@4
_imp__SetThreadStackGuarantee@4        DD OFFSET wall_SetThreadStackGuarantee@4
_imp__RegGetValueW@28                  DD OFFSET wall_RegGetValueW@28
_imp__CoTaskMemAlloc@4                 DD OFFSET wall_CoTaskMemAlloc@4
_imp__CoTaskMemFree@4                  DD OFFSET wall_CoTaskMemFree@4
_imp__CoCreateFreeThreadedMarshaler@8  DD OFFSET wall_CoCreateFreeThreadedMarshaler@8
_imp__SHCreateDataObject@24            DD OFFSET wall_SHCreateDataObject@24

_imp_FlsAlloc                          DD OFFSET wall_FlsAlloc@4
_imp_FlsFree                           DD OFFSET wall_FlsFree@4
_imp_FlsSetValue                       DD OFFSET wall_FlsSetValue@8
_imp_FlsGetValue                       DD OFFSET wall_FlsGetValue@4
_imp_SetThreadStackGuarantee          DD OFFSET wall_SetThreadStackGuarantee@4
_imp_RegGetValueW                      DD OFFSET wall_RegGetValueW@28
_imp_CoTaskMemAlloc                    DD OFFSET wall_CoTaskMemAlloc@4
_imp_CoTaskMemFree                     DD OFFSET wall_CoTaskMemFree@4
_imp_CoCreateFreeThreadedMarshaler     DD OFFSET wall_CoCreateFreeThreadedMarshaler@8
_imp_SHCreateDataObject                DD OFFSET wall_SHCreateDataObject@24
END
