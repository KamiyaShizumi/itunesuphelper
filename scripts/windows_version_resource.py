"""Normalize the version strings while preserving Tauri's numeric PE version."""

# SPDX-License-Identifier: GPL-3.0-or-later

import ctypes
from ctypes import wintypes as win
import struct


VERSION_TYPE = 16
VERSION_ID = 1
PE_FIXED_INFO_SIGNATURE = bytes.fromhex("bd04effe")


def normalize_version_resource(path, semver, version, parts):
    expected = struct.pack("<4H", parts[1], parts[0], parts[3], parts[2])
    original_string = (semver + "\0").encode("utf-16le")
    replacement = (version + "\0").encode("utf-16le")
    if len(original_string) != len(replacement):
        raise ValueError("Version strings must have the same UTF-16 length.")
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    pointer = ctypes.c_void_p
    lang_callback = ctypes.WINFUNCTYPE(win.BOOL, win.HMODULE, pointer, pointer, win.WORD, ctypes.c_ssize_t)

    def api(name, result, *arguments):
        function = getattr(kernel, name)
        function.restype = result
        function.argtypes = arguments
        return function

    def require(value):
        if not value:
            raise ctypes.WinError(ctypes.get_last_error())
        return value

    load = api("LoadLibraryExW", win.HMODULE, win.LPCWSTR, win.HANDLE, win.DWORD)
    release = api("FreeLibrary", win.BOOL, win.HMODULE)
    enumerate_languages = api("EnumResourceLanguagesW", win.BOOL, win.HMODULE, pointer, pointer,
                              lang_callback, ctypes.c_ssize_t)
    find = api("FindResourceExW", win.HANDLE, win.HMODULE, pointer, pointer, win.WORD)
    size = api("SizeofResource", win.DWORD, win.HMODULE, win.HANDLE)
    load_resource = api("LoadResource", win.HANDLE, win.HMODULE, win.HANDLE)
    lock_resource = api("LockResource", pointer, win.HANDLE)
    begin = api("BeginUpdateResourceW", win.HANDLE, win.LPCWSTR, win.BOOL)
    update = api("UpdateResourceW", win.BOOL, win.HANDLE, pointer, pointer, win.WORD,
                 pointer, win.DWORD)
    end = api("EndUpdateResourceW", win.BOOL, win.HANDLE, win.BOOL)

    def resources():
        values = {}

        @lang_callback
        def visit(_module, _type, _name, language, _data):
            values[language] = None
            return True

        module = require(load(str(path), None, 0x22))  # Data file and image resource, without executing code.
        try:
            require(enumerate_languages(module, VERSION_TYPE, VERSION_ID, visit, 0))
            for language in values:
                handle = require(find(module, VERSION_TYPE, VERSION_ID, language))
                count = require(size(module, handle))
                contents = require(lock_resource(require(load_resource(module, handle))))
                values[language] = ctypes.string_at(contents, count)
            return values
        finally:
            require(release(module))

    versions = resources()
    changed = {}
    for language, data in versions.items():
        fixed = data.find(PE_FIXED_INFO_SIGNATURE)
        if (fixed == -1 or data[fixed + 8:fixed + 16] != expected
                or data[fixed + 16:fixed + 24] != expected or data.count(original_string) != 2):
            raise ValueError("Unexpected numeric or string version in the compiled Windows executable.")
        changed[language] = data.replace(original_string, replacement)
    handle = require(begin(str(path), False))
    try:
        for language, data in changed.items():
            buffer = ctypes.create_string_buffer(data)
            require(update(handle, VERSION_TYPE, VERSION_ID, language, buffer, len(data)))
    except BaseException:
        end(handle, True)
        raise
    require(end(handle, False))
    if resources() != changed:
        raise ValueError("Windows executable version could not be verified after stamping.")
