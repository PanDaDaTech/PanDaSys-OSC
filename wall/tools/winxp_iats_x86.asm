; Published IAT slots for the Windows XP compatibility shims (x86).
; Pairs with winxp_compat.c; placed ahead of kernel32/advapi32/ole32 import libraries.
;
; Two naming families are exported:
;   * __imp__<Name>@<N>  - stdcall-decorated, referenced by Rust std / classic import libraries
;   * __imp_<Name>       - undecorated, referenced by `windows` crate raw-dylib imports
;     (windows-link) on i686; without these the linker falls back to combase.dll/shell32.dll.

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

PUBLIC __imp__FlsAlloc@4
PUBLIC __imp__FlsFree@4
PUBLIC __imp__FlsSetValue@8
PUBLIC __imp__FlsGetValue@4
PUBLIC __imp__SetThreadStackGuarantee@4
PUBLIC __imp__RegGetValueW@28
PUBLIC __imp__CoTaskMemAlloc@4
PUBLIC __imp__CoTaskMemFree@4
PUBLIC __imp__CoCreateFreeThreadedMarshaler@8
PUBLIC __imp__SHCreateDataObject@24

PUBLIC __imp_FlsAlloc
PUBLIC __imp_FlsFree
PUBLIC __imp_FlsSetValue
PUBLIC __imp_FlsGetValue
PUBLIC __imp_SetThreadStackGuarantee
PUBLIC __imp_RegGetValueW
PUBLIC __imp_CoTaskMemAlloc
PUBLIC __imp_CoTaskMemFree
PUBLIC __imp_CoCreateFreeThreadedMarshaler
PUBLIC __imp_SHCreateDataObject

.data
__imp__FlsAlloc@4                      DD OFFSET wall_FlsAlloc@4
__imp__FlsFree@4                       DD OFFSET wall_FlsFree@4
__imp__FlsSetValue@8                   DD OFFSET wall_FlsSetValue@8
__imp__FlsGetValue@4                   DD OFFSET wall_FlsGetValue@4
__imp__SetThreadStackGuarantee@4       DD OFFSET wall_SetThreadStackGuarantee@4
__imp__RegGetValueW@28                 DD OFFSET wall_RegGetValueW@28
__imp__CoTaskMemAlloc@4                DD OFFSET wall_CoTaskMemAlloc@4
__imp__CoTaskMemFree@4                 DD OFFSET wall_CoTaskMemFree@4
__imp__CoCreateFreeThreadedMarshaler@8 DD OFFSET wall_CoCreateFreeThreadedMarshaler@8
__imp__SHCreateDataObject@24           DD OFFSET wall_SHCreateDataObject@24

__imp_FlsAlloc                         DD OFFSET wall_FlsAlloc@4
__imp_FlsFree                          DD OFFSET wall_FlsFree@4
__imp_FlsSetValue                      DD OFFSET wall_FlsSetValue@8
__imp_FlsGetValue                      DD OFFSET wall_FlsGetValue@4
__imp_SetThreadStackGuarantee         DD OFFSET wall_SetThreadStackGuarantee@4
__imp_RegGetValueW                     DD OFFSET wall_RegGetValueW@28
__imp_CoTaskMemAlloc                   DD OFFSET wall_CoTaskMemAlloc@4
__imp_CoTaskMemFree                    DD OFFSET wall_CoTaskMemFree@4
__imp_CoCreateFreeThreadedMarshaler    DD OFFSET wall_CoCreateFreeThreadedMarshaler@8
__imp_SHCreateDataObject               DD OFFSET wall_SHCreateDataObject@24
END
